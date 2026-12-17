use crate::config::ConnectorConfig;
use crate::connectors::spreadsheet::SpreadsheetConnector;
use crate::connectors::Connector;
use crate::domain::{ArtifactRelationship, KnowledgeArtifact};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

#[derive(Debug, Deserialize)]
struct ServiceAccountKey {
    client_email: String,
    private_key: String,
    token_uri: Option<String>,
}

#[derive(Debug, Serialize)]
struct JwtClaims {
    iss: String,
    scope: String,
    aud: String,
    exp: i64,
    iat: i64,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

pub struct GoogleSheetsConnector {
    id: String,
    config: ConnectorConfig,
    client: reqwest::Client,
    cached_token: Arc<Mutex<Option<(String, DateTime<Utc>)>>>,
}

impl GoogleSheetsConnector {
    pub fn new(id: String, config: ConnectorConfig) -> Result<Self> {
        let client = reqwest::Client::builder().build()?;
        Ok(Self {
            id,
            config,
            client,
            cached_token: Arc::new(Mutex::new(None)),
        })
    }

    /// Obtain a valid Google OAuth2 Access Token using Service Account JWT or OAuth Refresh Token
    async fn get_access_token(&self) -> Result<String> {
        let mut lock = self.cached_token.lock().await;

        let now = Utc::now();
        if let Some((ref token, expiry)) = *lock {
            if expiry > now + chrono::Duration::minutes(5) {
                return Ok(token.clone());
            }
        }

        let auth_type = self.config.auth_type.as_deref().unwrap_or("");
        let mut access_token = self.config.access_token.clone();
        let mut refresh_token = self.config.refresh_token.clone();
        let mut client_id = self.config.client_id.clone();
        let mut client_secret = self.config.client_secret.clone();

        if access_token.as_ref().map(|t| t.trim().is_empty()).unwrap_or(true)
            && refresh_token.as_ref().map(|t| t.trim().is_empty()).unwrap_or(true)
        {
            if let Ok(default_path) = crate::Config::default_config_path() {
                if let Ok(global_cfg) = crate::Config::load_from_path(&default_path) {
                    for c in global_cfg.connectors.values() {
                        if c.provider == "google_sheets" {
                            if access_token.is_none()
                                && c.access_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false)
                            {
                                access_token = c.access_token.clone();
                            }
                            if refresh_token.is_none()
                                && c.refresh_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false)
                            {
                                refresh_token = c.refresh_token.clone();
                            }
                            if client_id.is_none() {
                                client_id = c.client_id.clone();
                            }
                            if client_secret.is_none() {
                                client_secret = c.client_secret.clone();
                            }
                        }
                    }
                }
            }
        }

        let has_refresh = refresh_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false);
        let has_access = access_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false);

        if auth_type == "oauth" || has_refresh || has_access {
            if let Some(ref rt) = refresh_token.as_ref().filter(|t| !t.trim().is_empty()) {
                let cid = client_id
                    .clone()
                    .or_else(|| std::env::var("GOOGLE_CLIENT_ID").ok())
                    .unwrap_or_default();

                let csec = client_secret
                    .clone()
                    .or_else(|| std::env::var("GOOGLE_CLIENT_SECRET").ok())
                    .unwrap_or_default();

                let token_uri = "https://oauth2.googleapis.com/token";
                let params = [
                    ("client_id", cid.as_str()),
                    ("client_secret", csec.as_str()),
                    ("refresh_token", rt.as_str()),
                    ("grant_type", "refresh_token"),
                ];

                let res = self
                    .client
                    .post(token_uri)
                    .form(&params)
                    .send()
                    .await
                    .context("Failed to request OAuth2 token refresh from Google")?;

                if res.status().is_success() {
                    if let Ok(token_resp) = res.json::<TokenResponse>().await {
                        let expires_at = now + chrono::Duration::seconds(token_resp.expires_in as i64);
                        *lock = Some((token_resp.access_token.clone(), expires_at));
                        return Ok(token_resp.access_token);
                    }
                }
            }

            if let Some(ref at) = access_token.as_ref().filter(|t| !t.trim().is_empty()) {
                let expires_at = now + chrono::Duration::hours(1);
                *lock = Some((at.to_string(), expires_at));
                return Ok(at.to_string());
            }

            anyhow::bail!("Google Sheets OAuth authorization is missing. Please click '+ Add New Account' to sign in with Google.");
        }

        let key_path = self
            .config
            .service_account_key
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("service_account_key path or refresh_token is required in config for google_sheets connector"))?;

        let key_content = fs::read_to_string(key_path)
            .with_context(|| format!("Failed to read Service Account key file at {}", key_path))?;

        let sa: ServiceAccountKey = serde_json::from_str(&key_content)
            .with_context(|| "Failed to parse Service Account JSON key file")?;

        let now_sec = Utc::now().timestamp();
        let token_uri = sa.token_uri.unwrap_or_else(|| "https://oauth2.googleapis.com/token".to_string());

        let claims = JwtClaims {
            iss: sa.client_email.clone(),
            scope: "https://www.googleapis.com/auth/spreadsheets.readonly".to_string(),
            aud: token_uri.clone(),
            exp: now_sec + 3600,
            iat: now_sec,
        };

        let encoding_key = EncodingKey::from_rsa_pem(sa.private_key.as_bytes())
            .context("Failed to parse RSA private key from Service Account")?;

        let header = Header::new(Algorithm::RS256);
        let jwt = encode(&header, &claims, &encoding_key)
            .context("Failed to generate RS256 signed JWT for Google Auth")?;

        let params = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
            ("assertion", &jwt),
        ];

        let res = self
            .client
            .post(&token_uri)
            .form(&params)
            .send()
            .await
            .context("Failed to request OAuth2 token from Google")?;

        if !res.status().is_success() {
            let err_text = res.text().await.unwrap_or_default();
            anyhow::bail!("Google OAuth2 token endpoint returned error: {}", err_text);
        }

        let token_resp: TokenResponse = res.json().await.context("Failed to parse Google token response")?;
        let expires_at = now + chrono::Duration::seconds(token_resp.expires_in as i64);

        *lock = Some((token_resp.access_token.clone(), expires_at));
        Ok(token_resp.access_token)
    }

    /// Perform HTTP GET request with rate limiting and exponential backoff on HTTP 429
    async fn send_with_retry(&self, url: &str, access_token: &str) -> Result<Value> {
        let mut retries = 0;
        let max_retries = 5;
        let mut delay_ms = 1000u64;

        loop {
            let res = self
                .client
                .get(url)
                .header(AUTHORIZATION, format!("Bearer {}", access_token))
                .header(CONTENT_TYPE, "application/json")
                .send()
                .await?;

            let status = res.status();
            if status.is_success() {
                let json_val: Value = res.json().await?;
                return Ok(json_val);
            } else if status.as_u16() == 429 || status.is_server_error() {
                if retries >= max_retries {
                    anyhow::bail!("Google API request failed after {} retries with status {}", max_retries, status);
                }
                retries += 1;
                // Add jitter
                let jitter = (rand_jitter() % 500) as u64;
                tokio::time::sleep(Duration::from_millis(delay_ms + jitter)).await;
                delay_ms *= 2;
            } else {
                let text = res.text().await.unwrap_or_default();
                anyhow::bail!("Google API error (status {}): {}", status, text);
            }
        }
    }

    /// Fetch metadata, values, and formatting for a single spreadsheet ID.
    ///
    /// Uses `spreadsheets.get?includeGridData=true` so each cell carries both
    /// its formatted value and its text format (including strikethrough).
    async fn process_sheet_id(&self, sheet_id: &str, access_token: &str) -> Result<Vec<KnowledgeArtifact>> {
        // Single request: metadata + grid data + formatting
        let grid_url = format!(
            "https://sheets.googleapis.com/v4/spreadsheets/{}?includeGridData=true",
            sheet_id
        );
        let sheet_doc = self.send_with_retry(&grid_url, access_token).await?;

        let mut artifacts = Vec::new();
        let threshold = self.config.confidence_threshold;
        let tab_filter = &self.config.tab_filter;

        let sheets_arr = match sheet_doc.get("sheets").and_then(|s| s.as_array()) {
            Some(arr) => arr,
            None => return Ok(Vec::new()),
        };

        for sheet in sheets_arr {
            let tab_name = sheet
                .get("properties")
                .and_then(|p| p.get("title"))
                .and_then(|v| v.as_str())
                .unwrap_or("Sheet1")
                .to_string();

            // ── Tab filter ──────────────────────────────────────────────────
            if !tab_filter.is_empty() {
                let lower_tab = tab_name.to_lowercase();
                let passes = tab_filter.iter().any(|f| lower_tab.contains(&f.to_lowercase()));
                if !passes {
                    tracing::debug!("Skipping Google Sheets tab '{}' (not in tab_filter)", tab_name);
                    continue;
                }
            }

            // Each sheet may have multiple contiguous data blocks; use the first.
            let row_data_arr = sheet
                .get("data")
                .and_then(|d| d.as_array())
                .and_then(|blocks| blocks.first())
                .and_then(|b| b.get("rowData"))
                .and_then(|rd| rd.as_array());

            let mut rows_matrix: Vec<Vec<String>> = Vec::new();

            if let Some(row_data) = row_data_arr {
                for row_obj in row_data {
                    let cell_values = row_obj.get("values").and_then(|v| v.as_array());
                    if let Some(cells) = cell_values {
                        let row_strs: Vec<String> = cells.iter().map(|cell| {
                            // ── Strikethrough filter ────────────────────────
                            let is_strikethrough = cell
                                .get("effectiveFormat")
                                .and_then(|ef| ef.get("textFormat"))
                                .and_then(|tf| tf.get("strikethrough"))
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);

                            if is_strikethrough {
                                return String::new();
                            }

                            // Use formattedValue (display string) if present
                            let raw = cell
                                .get("formattedValue")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");

                            // ── Clean cell ──────────────────────────────────
                            SpreadsheetConnector::clean_cell(raw.trim())
                        }).collect();
                        rows_matrix.push(row_strs);
                    } else {
                        // Row exists but has no cell data — keep empty row so
                        // row indices stay aligned.
                        rows_matrix.push(Vec::new());
                    }
                }
            }

            // Drop trailing fully-empty rows added for index alignment
            while rows_matrix.last().map(|r: &Vec<String>| r.iter().all(|c| c.is_empty())).unwrap_or(false) {
                rows_matrix.pop();
            }

            if rows_matrix.is_empty() {
                continue;
            }

                let headers = if rows_matrix.len() >= 2 && rows_matrix[0].iter().all(|c| !c.is_empty()) && rows_matrix[1].iter().all(|c| !c.is_empty()) {
                    SpreadsheetConnector::collapse_headers(&rows_matrix[..2])
                } else {
                    rows_matrix[0].iter().map(|s| s.to_lowercase().replace(' ', "_")).collect()
                };

                let sample_rows = rows_matrix.iter().skip(1).take(10).cloned().collect::<Vec<_>>();
                let classification = SpreadsheetConnector::classify_tab(&tab_name, &headers, &sample_rows, threshold);

                let start_idx = if rows_matrix.len() >= 2 && rows_matrix[0].iter().all(|c| !c.is_empty()) && rows_matrix[1].iter().all(|c| !c.is_empty()) {
                    2
                } else {
                    1
                };

                let mut active_section: Option<String> = None;

                for (row_idx, row) in rows_matrix.iter().enumerate().skip(start_idx) {
                    let non_empty_cells: Vec<&String> = row.iter().filter(|c| !c.trim().is_empty()).collect();
                    if non_empty_cells.is_empty() {
                        continue;
                    }

                    // Check if this row is a section header
                    if non_empty_cells.len() == 1 && SpreadsheetConnector::parse_requirement_id(non_empty_cells[0]).is_none() {
                        let sec_text = non_empty_cells[0].trim();
                        if sec_text.len() > 2 {
                            active_section = Some(sec_text.to_string());
                            continue;
                        }
                    }

                    let mut req_id = None;
                    let mut title = None;
                    let mut body_parts = Vec::new();
                    let mut relationships = Vec::new();

                    if let Some(ref sec) = active_section {
                        body_parts.push(format!("**Section**: {}", sec));
                    }

                    for (col_idx, cell_val) in row.iter().enumerate() {
                        if cell_val.is_empty() {
                            continue;
                        }

                        let header_name = headers.get(col_idx).cloned().unwrap_or_else(|| format!("col_{}", col_idx));

                        if req_id.is_none() {
                            if let Some(parsed) = SpreadsheetConnector::parse_requirement_id(cell_val) {
                                req_id = Some(parsed);
                            }
                        }

                        let multi = SpreadsheetConnector::split_multi_ids(cell_val);
                        for target in multi {
                            if let Some(ref current) = req_id {
                                if current.raw_id != target.raw_id {
                                    relationships.push(ArtifactRelationship {
                                        source_id: current.raw_id.clone(),
                                        target_id: target.raw_id.clone(),
                                        relationship_type: "references".to_string(),
                                    });
                                }
                            }
                        }

                        if title.is_none() && (header_name.contains("title") || header_name.contains("summary") || header_name.contains("description")) {
                            title = Some(cell_val.clone());
                        }

                        body_parts.push(format!("**{}**: {}", header_name, cell_val));
                    }

                    let fallback_id = format!("gsheets:{}:{}:R{}", sheet_id, tab_name, row_idx + 1);
                    let (source_id, kind, subcategory) = if let Some(ref parsed) = req_id {
                        (parsed.raw_id.clone(), parsed.target_kind.clone(), parsed.subcategory.clone())
                    } else {
                        (fallback_id, classification.target_kind.clone(), classification.category.clone())
                    };

                    let title_str = title.unwrap_or_else(|| {
                        row.iter()
                            .find(|c| {
                                let trimmed = c.trim();
                                if trimmed.is_empty() {
                                    return false;
                                }
                                if let Some(ref parsed) = req_id {
                                    if trimmed.eq_ignore_ascii_case(&parsed.raw_id) || trimmed.eq_ignore_ascii_case(&parsed.prefix) {
                                        return false;
                                    }
                                }
                                true
                            })
                            .cloned()
                            .unwrap_or_else(|| {
                                req_id.as_ref().map(|p| p.raw_id.clone()).unwrap_or_else(|| format!("Row {}", row_idx + 1))
                            })
                    });

                    let body_str = body_parts.join("\n\n");
                    let source_url = format!("https://docs.google.com/spreadsheets/d/{}/edit", sheet_id);
                    let artifact_id = KnowledgeArtifact::generate_id("google_sheets", sheet_id, &source_id);

                    let mut tags = vec!["google_sheets".to_string(), subcategory.clone(), tab_name.clone()];
                    if let Some(ref sec) = active_section {
                        let sec_tag = sec.to_lowercase().replace(' ', "_");
                        if !tags.contains(&sec_tag) {
                            tags.push(sec_tag);
                        }
                    }
                    if classification.needs_review {
                        tags.push("needs_review".to_string());
                    }

                    let summary = active_section.as_ref().map(|sec| format!("Section: {}", sec));
                    let checksum = KnowledgeArtifact::compute_checksum(&title_str, summary.as_deref(), &body_str, &tags);
                    let now = Utc::now();

                    let metadata = serde_json::json!({
                        "confidence_score": classification.score,
                        "needs_review": classification.needs_review,
                        "sheet_id": sheet_id,
                        "sheet_tab": tab_name,
                        "row_number": row_idx + 1,
                        "subcategory": subcategory,
                        "section": active_section,
                    });

                    artifacts.push(KnowledgeArtifact {
                        id: artifact_id,
                        kind,
                        title: title_str,
                        summary,
                        body: body_str,
                        provider: "google_sheets".to_string(),
                        source_id,
                        source_url,
                        repository: None,
                        tags,
                        relationships,
                        created_at: Some(now),
                        updated_at: now,
                        synced_at: now,
                        checksum,
                        metadata,
                    });
                }
        }

        Ok(artifacts)
    }
}

fn rand_jitter() -> u64 {
    let now = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    (now % 1000) as u64
}

mod urlencoding {
    pub fn encode(s: &str) -> String {
        s.chars()
            .map(|c| match c {
                'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
                _ => format!("%{:02X}", c as u32),
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl Connector for GoogleSheetsConnector {
    fn id(&self) -> &str {
        &self.id
    }

    fn provider(&self) -> &str {
        "google_sheets"
    }

    async fn fetch_modified(&self, _since: Option<DateTime<Utc>>) -> Result<Vec<KnowledgeArtifact>> {
        let access_token = self.get_access_token().await?;
        let mut all_artifacts = Vec::new();

        for sheet_id in &self.config.sheet_ids {
            match self.process_sheet_id(sheet_id, &access_token).await {
                Ok(arts) => all_artifacts.extend(arts),
                Err(err) => {
                    tracing::error!("Error fetching Google Sheet '{}': {:#}", sheet_id, err);
                }
            }
        }

        Ok(all_artifacts)
    }
}
