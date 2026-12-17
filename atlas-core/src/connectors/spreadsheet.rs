use crate::config::ConnectorConfig;
use crate::connectors::Connector;
use crate::domain::{ArtifactKind, ArtifactRelationship, KnowledgeArtifact};
use anyhow::{Context, Result};
use calamine::{Data, Reader, Xlsx};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Result of confidence-based classification for a spreadsheet tab
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClassificationResult {
    pub score: f64,
    pub category: String,
    pub needs_review: bool,
    pub target_kind: ArtifactKind,
}

/// Parsed requirement ID details
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRequirementId {
    pub raw_id: String,
    pub prefix: String,
    pub number: u64,
    pub subcategory: String,
    pub target_kind: ArtifactKind,
}

pub struct SpreadsheetConnector {
    id: String,
    config: ConnectorConfig,
    client: reqwest::Client,
    root_paths: Vec<PathBuf>,
}

impl SpreadsheetConnector {
    pub fn new(id: String, config: ConnectorConfig) -> Result<Self> {
        let client = reqwest::Client::builder().build()?;
        let paths = config.get_paths();
        let root_paths: Vec<PathBuf> = if paths.is_empty() {
            vec![PathBuf::from(".")]
        } else {
            paths.iter().map(PathBuf::from).collect()
        };

        Ok(Self {
            id,
            config,
            client,
            root_paths,
        })
    }

    // ------------------------------------------------------------------
    // Data-cleaning helpers
    // ------------------------------------------------------------------

    /// Remove non-printable / zero-width characters, normalise whitespace,
    /// and drop Excel formula strings (those starting with `=`).
    pub fn clean_cell(raw: &str) -> String {
        // Strip zero-width and other invisible Unicode code-points
        let filtered: String = raw
            .chars()
            .filter(|c| !matches!(*c, '\u{200B}'..='\u{200D}' | '\u{FEFF}' | '\u{00AD}'))
            .collect();

        let trimmed = filtered.trim();

        // Treat bare Excel formulas as empty
        if trimmed.starts_with('=') {
            return String::new();
        }

        // Collapse internal runs of whitespace into a single space
        let re = Regex::new(r"[ \t]+").unwrap();
        re.replace_all(trimmed, " ").into_owned()
    }

    /// Apply `clean_cell` to every element in a row.
    fn clean_row(row: Vec<String>) -> Vec<String> {
        row.into_iter().map(|c| Self::clean_cell(&c)).collect()
    }

    // ------------------------------------------------------------------
    // Tab-filter helper
    // ------------------------------------------------------------------

    /// Returns `true` when this tab should be processed.
    ///
    /// - If `tab_filter` in the config is **empty**, ALL tabs pass.
    /// - Otherwise the tab name must contain at least one of the filter
    ///   tokens (case-insensitive substring match).
    fn tab_matches_filter(&self, tab_name: &str) -> bool {
        if self.config.tab_filter.is_empty() {
            return true;
        }
        let lower = tab_name.to_lowercase();
        self.config
            .tab_filter
            .iter()
            .any(|f| lower.contains(&f.to_lowercase()))
    }

    fn parse_csv_content(&self, file_path: &str, content: &str, artifacts: &mut Vec<KnowledgeArtifact>) {
        let mut lines = content.lines().peekable();
        if lines.peek().is_none() {
            return;
        }

        let has_header = self.config.has_header_row.unwrap_or(true);
        let mut headers: Vec<String> = Vec::new();
        let max_rows = self.config.max_rows_per_sheet.unwrap_or(10000);

        let file_name = std::path::Path::new(file_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(file_path);

        let workbook_source_id = format!("workbook:{}", file_name);
        let workbook_canonical_id = KnowledgeArtifact::generate_id("spreadsheet", file_path, &workbook_source_id);
        let workbook_checksum = KnowledgeArtifact::compute_checksum(file_name, None, "", &[]);

        artifacts.push(KnowledgeArtifact {
            id: workbook_canonical_id,
            kind: ArtifactKind::Document,
            title: format!("Workbook: {}", file_name),
            summary: None,
            body: format!("Spreadsheet File: {}", file_path),
            provider: "spreadsheet".to_string(),
            source_id: workbook_source_id.clone(),
            source_url: file_path.to_string(),
            repository: None,
            tags: vec!["spreadsheet:workbook".to_string()],
            relationships: Vec::new(),
            created_at: None,
            updated_at: Utc::now(),
            synced_at: Utc::now(),
            checksum: workbook_checksum,
            metadata: Value::Null,
        });

        let mut row_idx = 0;
        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let cols: Vec<&str> = trimmed.split(',').map(|s| s.trim_matches('"')).collect();

            if row_idx == 0 && has_header {
                headers = cols.iter().map(|s| s.to_string()).collect();
                row_idx += 1;
                continue;
            }

            if row_idx > max_rows {
                break;
            }

            let mut row_dict = serde_json::Map::new();
            let mut row_body = String::new();

            for (idx, val) in cols.iter().enumerate() {
                let col_name = headers
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| format!("Column {}", idx + 1));
                row_dict.insert(col_name.clone(), Value::String(val.to_string()));
                row_body.push_str(&format!("{}: {}\n", col_name, val));
            }

            let row_source_id = format!("{}:row-{}", file_name, row_idx);
            let row_canonical_id = KnowledgeArtifact::generate_id("spreadsheet", file_path, &row_source_id);
            let row_checksum = KnowledgeArtifact::compute_checksum(&format!("Row {}", row_idx), None, &row_body, &[]);

            artifacts.push(KnowledgeArtifact {
                id: row_canonical_id,
                kind: ArtifactKind::Ticket,
                title: format!("{} [Row {}]", file_name, row_idx),
                summary: None,
                body: row_body,
                provider: "spreadsheet".to_string(),
                source_id: row_source_id.clone(),
                source_url: format!("{}#row-{}", file_path, row_idx),
                repository: None,
                tags: vec!["spreadsheet:row".to_string()],
                relationships: vec![ArtifactRelationship {
                    source_id: row_source_id,
                    target_id: workbook_source_id.clone(),
                    relationship_type: "belongs_to".to_string(),
                }],
                created_at: None,
                updated_at: Utc::now(),
                synced_at: Utc::now(),
                checksum: row_checksum,
                metadata: Value::Object(row_dict),
            });

            row_idx += 1;
        }
    }

    /// Classify a tab and its column headers based on weighted scoring matrix
    pub fn classify_tab(
        tab_name: &str,
        headers: &[String],
        sample_rows: &[Vec<String>],
        custom_threshold: Option<f64>,
    ) -> ClassificationResult {
        let threshold = custom_threshold.unwrap_or(0.85);
        let lower_tab = tab_name.to_lowercase();

        let mut weights: f64 = 0.0;
        let mut penalties: f64 = 0.0;

        // Positive Signals (+ Weight)
        // Tab matches exact target token (+0.60)
        let exact_target_tokens = ["user stories", "backlog", "requirements", "prd", "user story", "specs", "specifications"];
        if exact_target_tokens.iter().any(|&token| lower_tab.contains(token)) {
            weights += 0.60;
        }

        // Column headers match target schema (+0.35)
        let target_headers = [
            "story id", "acceptance criteria", "br", "sr", "requirement id",
            "req id", "user story", "business rule", "system requirement", "ac"
        ];
        let has_target_header = headers.iter().any(|h| {
            let lh = h.to_lowercase();
            target_headers.iter().any(|&th| lh.contains(th))
        });
        if has_target_header {
            weights += 0.35;
        }

        // Contains prefix-coded rows (BR01, SR01, US-101) (+0.30)
        let mut has_prefix_rows = false;
        for row in sample_rows {
            for cell in row {
                if Self::parse_requirement_id(cell).is_some() {
                    has_prefix_rows = true;
                    break;
                }
            }
            if has_prefix_rows {
                break;
            }
        }
        if has_prefix_rows {
            weights += 0.30;
        }

        // Negative Penalties (- Weight)
        // Tab contains ambiguity tokens (-0.50)
        let ambiguity_tokens = ["retro", "notes", "flags", "config", "archive", "meeting", "minutes"];
        if ambiguity_tokens.iter().any(|&token| lower_tab.contains(token)) {
            penalties += 0.50;
        }

        // Mixed column types without clear ID column (-0.30)
        if !has_target_header && !has_prefix_rows {
            penalties += 0.30;
        }

        let raw_diff = weights - penalties;
        let raw_score = if raw_diff < 0.0 { 0.0 } else if raw_diff > 1.0 { 1.0 } else { raw_diff };
        let score = (raw_score * 100.0).round() / 100.0;

        let needs_review = score < threshold;

        let is_user_story = lower_tab.contains("story") || lower_tab.contains("stories") ||
            headers.iter().any(|h| h.to_lowercase().contains("user story") || h.to_lowercase().contains("story id"));

        let target_kind = if is_user_story {
            ArtifactKind::UserStory
        } else {
            ArtifactKind::Requirement
        };

        let category = if is_user_story {
            "user_story".to_string()
        } else {
            "requirement".to_string()
        };

        ClassificationResult {
            score,
            category,
            needs_review,
            target_kind,
        }
    }

    /// Generic extensible regex parser: ^[A-Z]{2,6}[-_]?\d{1,6}$
    pub fn parse_requirement_id(cell_text: &str) -> Option<ParsedRequirementId> {
        let trimmed = cell_text.trim();
        let re = Regex::new(r"^(?i)([A-Z]{1,6})[-_\s]?(\d{1,6})$").ok()?;
        let caps = re.captures(trimmed)?;

        let prefix = caps.get(1)?.as_str().to_uppercase();
        let num_str = caps.get(2)?.as_str();
        let number: u64 = num_str.parse().ok()?;

        let (subcategory, target_kind) = match prefix.as_str() {
            "US" | "STORY" => ("user_story".to_string(), ArtifactKind::UserStory),
            "BR" => ("business_requirement".to_string(), ArtifactKind::Requirement),
            "BL" => ("business_rule".to_string(), ArtifactKind::Requirement),
            "SR" => ("system_requirement".to_string(), ArtifactKind::Requirement),
            "SL" => ("system_rule".to_string(), ArtifactKind::Requirement),
            "OS" => ("out_of_scope".to_string(), ArtifactKind::Requirement),
            "R" => ("requirement".to_string(), ArtifactKind::Requirement),
            _ => ("requirement".to_string(), ArtifactKind::Requirement),
        };

        Some(ParsedRequirementId {
            raw_id: format!("{}{}", prefix, num_str),
            prefix,
            number,
            subcategory,
            target_kind,
        })
    }

    /// Split multi-ID cell strings using regex pattern [,;&/\s]+
    pub fn split_multi_ids(text: &str) -> Vec<ParsedRequirementId> {
        let mut results = Vec::new();
        let re_split = Regex::new(r"[,;&/\s]+").unwrap();
        for token in re_split.split(text) {
            let clean = token.trim();
            if let Some(parsed) = Self::parse_requirement_id(clean) {
                if !results.iter().any(|p: &ParsedRequirementId| p.raw_id == parsed.raw_id) {
                    results.push(parsed);
                }
            }
        }
        results
    }

    /// Collapse up to 3 stacked header rows into normalized keys
    pub fn collapse_headers(header_rows: &[Vec<String>]) -> Vec<String> {
        if header_rows.is_empty() {
            return Vec::new();
        }

        let max_cols = header_rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut collapsed = Vec::with_capacity(max_cols);

        for col_idx in 0..max_cols {
            let mut parts = Vec::new();
            for row in header_rows.iter().take(3) {
                if col_idx < row.len() {
                    let val = row[col_idx].trim();
                    if !val.is_empty() && !parts.contains(&val) {
                        parts.push(val);
                    }
                }
            }
            if parts.is_empty() {
                collapsed.push(format!("column_{}", col_idx + 1));
            } else {
                let key = parts.join("_").to_lowercase().replace(' ', "_");
                collapsed.push(key);
            }
        }

        collapsed
    }

    /// Ingest a local .xlsx file
    fn process_xlsx(&self, file_path: &Path) -> Result<Vec<KnowledgeArtifact>> {
        let mut artifacts = Vec::new();
        let mut excel: Xlsx<_> = calamine::open_workbook(file_path)
            .with_context(|| format!("Failed to open Excel file at {:?}", file_path))?;

        let sheet_names = excel.sheet_names().to_vec();
        let threshold = self.config.confidence_threshold;

        for sheet_name in sheet_names {
            // ── Tab filter ─────────────────────────────────────────────
            if !self.tab_matches_filter(&sheet_name) {
                tracing::debug!("Skipping tab '{}' (not in tab_filter)", sheet_name);
                continue;
            }

            if let Ok(range) = excel.worksheet_range(&sheet_name) {
                let mut rows_matrix: Vec<Vec<String>> = Vec::new();
                for row in range.rows() {
                    let row_strs: Vec<String> = row.iter().map(|cell| {
                        match cell {
                            Data::String(s) => s.trim().to_string(),
                            Data::Float(f) => f.to_string(),
                            Data::Int(i) => i.to_string(),
                            Data::Bool(b) => b.to_string(),
                            Data::DateTime(d) => d.to_string(),
                            Data::Error(e) => format!("{:?}", e),
                            Data::Empty => String::new(),
                            _ => cell.to_string(),
                        }
                    }).collect();
                    // ── Clean each row before further processing ───────
                    rows_matrix.push(Self::clean_row(row_strs));
                }

                if rows_matrix.is_empty() {
                    continue;
                }

                let headers = if rows_matrix.len() >= 2 && rows_matrix[0].iter().all(|c| !c.is_empty()) && rows_matrix[1].iter().all(|c| !c.is_empty()) {
                    Self::collapse_headers(&rows_matrix[..2])
                } else {
                    rows_matrix[0].iter().map(|s| s.to_lowercase().replace(' ', "_")).collect()
                };

                let sample_rows = rows_matrix.iter().skip(1).take(10).cloned().collect::<Vec<_>>();
                let classification = Self::classify_tab(&sheet_name, &headers, &sample_rows, threshold);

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

                    // Check if this row is a section header (e.g. "Business Requirements", "Business Rules", "System Requirements", "Out of Scope")
                    if non_empty_cells.len() == 1 && Self::parse_requirement_id(non_empty_cells[0]).is_none() {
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
                            if let Some(parsed) = Self::parse_requirement_id(cell_val) {
                                req_id = Some(parsed);
                            }
                        }

                        let multi = Self::split_multi_ids(cell_val);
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

                        if title.is_none() && (header_name.contains("title") || header_name.contains("summary") || header_name.contains("description") || header_name.contains("name")) {
                            if Self::parse_requirement_id(cell_val).is_none() {
                                title = Some(cell_val.clone());
                            }
                        }

                        body_parts.push(format!("**{}**: {}", header_name, cell_val));
                    }

                    let clean_sheet = sheet_name.replace(' ', "");
                    let fallback_id = format!("{}:R{}", clean_sheet, row_idx + 1);

                    let (source_id, kind, subcategory) = if let Some(ref parsed) = req_id {
                        (parsed.raw_id.clone(), parsed.target_kind.clone(), parsed.subcategory.clone())
                    } else {
                        (fallback_id, classification.target_kind.clone(), classification.category.clone())
                    };

                    let file_stem = file_path.file_name().and_then(|n| n.to_str()).unwrap_or("spreadsheet");
                    if let Ok(ticket_re) = Regex::new(r"(?i)\b([A-Z]{2,10})\s*[-_]\s*([0-9]{1,6})\b") {
                        for cap in ticket_re.captures_iter(file_stem) {
                            if let (Some(prefix), Some(num)) = (cap.get(1), cap.get(2)) {
                                let ticket_key = format!("{}-{}", prefix.as_str().to_uppercase(), num.as_str());
                                if ticket_key != source_id {
                                    relationships.push(ArtifactRelationship {
                                        source_id: source_id.clone(),
                                        target_id: ticket_key,
                                        relationship_type: "references".to_string(),
                                    });
                                }
                            }
                        }
                    }

                    let title_str = title.unwrap_or_else(|| {
                        row.iter()
                            .find(|c| {
                                let trimmed = c.trim();
                                if trimmed.is_empty() {
                                    return false;
                                }
                                if Self::parse_requirement_id(trimmed).is_some() {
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
                    let artifact_id = KnowledgeArtifact::generate_id("spreadsheet", &file_path.to_string_lossy(), &source_id);

                    let mut tags = vec!["spreadsheet".to_string(), subcategory.clone(), sheet_name.clone()];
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
                        "sheet_tab": sheet_name,
                        "row_number": row_idx + 1,
                        "subcategory": subcategory,
                        "section": active_section,
                        "file_path": file_path.to_string_lossy(),
                    });

                    artifacts.push(KnowledgeArtifact {
                        id: artifact_id,
                        kind,
                        title: title_str,
                        summary,
                        body: body_str,
                        provider: "spreadsheet".to_string(),
                        source_id,
                        source_url: format!("file://{}", file_path.to_string_lossy()),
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
        }

        Ok(artifacts)
    }

    /// Ingest a local .csv file
    fn process_csv(&self, file_path: &Path) -> Result<Vec<KnowledgeArtifact>> {
        let mut artifacts = Vec::new();
        let file_content = fs::read_to_string(file_path)?;
        let mut rdr = csv::ReaderBuilder::new().has_headers(true).from_reader(file_content.as_bytes());

        let headers: Vec<String> = rdr.headers()?.iter().map(|h| Self::clean_cell(h.trim()).to_lowercase().replace(' ', "_")).collect();
        let file_stem = file_path.file_name().and_then(|n| n.to_str()).unwrap_or("data.csv");

        // ── Tab filter for CSV (uses filename as tab name) ──────────────
        if !self.tab_matches_filter(file_stem) {
            tracing::debug!("Skipping CSV file '{}' (not in tab_filter)", file_stem);
            return Ok(Vec::new());
        }

        let mut rows_matrix = Vec::new();
        for result in rdr.records() {
            let record = result?;
            // Clean every cell as it is read
            let row_strs: Vec<String> = record.iter().map(|s| Self::clean_cell(s.trim())).collect();
            rows_matrix.push(row_strs);
        }

        let classification = Self::classify_tab(file_stem, &headers, &rows_matrix.iter().take(10).cloned().collect::<Vec<_>>(), self.config.confidence_threshold);

        let mut active_section: Option<String> = None;

        for (row_idx, row) in rows_matrix.iter().enumerate() {
            let non_empty_cells: Vec<&String> = row.iter().filter(|c| !c.trim().is_empty()).collect();
            if non_empty_cells.is_empty() {
                continue;
            }

            // Check if this row is a section header
            if non_empty_cells.len() == 1 && Self::parse_requirement_id(non_empty_cells[0]).is_none() {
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
                    if let Some(parsed) = Self::parse_requirement_id(cell_val) {
                        req_id = Some(parsed);
                    }
                }

                let multi = Self::split_multi_ids(cell_val);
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
                    if Self::parse_requirement_id(cell_val).is_none() {
                        title = Some(cell_val.clone());
                    }
                }

                body_parts.push(format!("**{}**: {}", header_name, cell_val));
            }

            let fallback_id = format!("{}:R{}", file_stem, row_idx + 1);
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
                        if Self::parse_requirement_id(trimmed).is_some() {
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
            let artifact_id = KnowledgeArtifact::generate_id("spreadsheet", &file_path.to_string_lossy(), &source_id);

            let mut tags = vec!["csv".to_string(), subcategory.clone()];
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
                "row_number": row_idx + 1,
                "subcategory": subcategory,
                "section": active_section,
                "file_path": file_path.to_string_lossy(),
            });

            artifacts.push(KnowledgeArtifact {
                id: artifact_id,
                kind,
                title: title_str,
                summary,
                body: body_str,
                provider: "spreadsheet".to_string(),
                source_id,
                source_url: format!("file://{}", file_path.to_string_lossy()),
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

        Ok(artifacts)
    }
}

#[async_trait::async_trait]
impl Connector for SpreadsheetConnector {
    fn id(&self) -> &str {
        &self.id
    }

    fn provider(&self) -> &str {
        "spreadsheet"
    }

    async fn fetch_modified(&self, _since: Option<DateTime<Utc>>) -> Result<Vec<KnowledgeArtifact>> {
        let mut artifacts = Vec::new();
        let paths = self.config.get_paths();

        // 1. Process explicit path / HTTP URL entries
        for path_str in &paths {
            if path_str.starts_with("http://") || path_str.starts_with("https://") {
                let target_url = transform_google_sheets_url(path_str);
                let mut req = self.client.get(&target_url);

                if let Some(token) = &self.config.api_token {
                    if !token.is_empty() {
                        req = req.bearer_auth(token);
                    }
                }

                if let Ok(res) = req.send().await {
                    if res.status().is_success() {
                        if let Ok(text) = res.text().await {
                            self.parse_csv_content(path_str, &text, &mut artifacts);
                        }
                    }
                }
            } else if let Ok(content) = std::fs::read_to_string(path_str) {
                self.parse_csv_content(path_str, &content, &mut artifacts);
            }
        }

        // 2. Fallback / supplementary directory & multi-format root_paths scanning (XLSX, XLS, ODS, CSV)
        if artifacts.is_empty() {
            for root in &self.root_paths {
                if root.is_file() {
                    let ext = root.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if ext == "xlsx" || ext == "xls" || ext == "ods" {
                        if let Ok(arts) = self.process_xlsx(root) {
                            artifacts.extend(arts);
                        }
                    } else if ext == "csv" {
                        if let Ok(arts) = self.process_csv(root) {
                            artifacts.extend(arts);
                        }
                    }
                } else if root.is_dir() {
                    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
                        let path = entry.path();
                        if path.is_file() {
                            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                            if ext == "xlsx" || ext == "xls" || ext == "ods" {
                                if let Ok(arts) = self.process_xlsx(path) {
                                    artifacts.extend(arts);
                                }
                            } else if ext == "csv" {
                                if let Ok(arts) = self.process_csv(path) {
                                    artifacts.extend(arts);
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(artifacts)
    }
}

/// Automatically converts standard Google Sheets web URLs into direct CSV export URLs.
///
/// Example:
/// `https://docs.google.com/spreadsheets/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/edit#gid=0`
/// -> `https://docs.google.com/spreadsheets/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/export?format=csv&gid=0`
pub fn transform_google_sheets_url(url: &str) -> String {
    if !url.contains("docs.google.com/spreadsheets/d/") {
        return url.to_string();
    }

    if let Some(pos) = url.find("/d/") {
        let after_d = &url[pos + 3..];
        let sheet_id = match after_d.find('/') {
            Some(end) => &after_d[..end],
            None => after_d,
        };

        let gid = if let Some(gid_pos) = url.find("gid=") {
            let after_gid = &url[gid_pos + 4..];
            let end_pos = after_gid.find(|c: char| !c.is_ascii_digit()).unwrap_or(after_gid.len());
            Some(&after_gid[..end_pos])
        } else {
            None
        };

        if let Some(gid_val) = gid {
            format!("https://docs.google.com/spreadsheets/d/{}/export?format=csv&gid={}", sheet_id, gid_val)
        } else {
            format!("https://docs.google.com/spreadsheets/d/{}/export?format=csv", sheet_id)
        }
    } else {
        url.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_spreadsheet_connector_creation() {
        let mut cfg = ConnectorConfig::default();
        cfg.provider = "spreadsheet".to_string();

        let conn = SpreadsheetConnector::new("sheet-test".to_string(), cfg).unwrap();
        assert_eq!(conn.id(), "sheet-test");
        assert_eq!(conn.provider(), "spreadsheet");
    }

    #[tokio::test]
    async fn test_spreadsheet_parse_csv() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("data.csv");
        let csv_data = "Name,Role,Status\nAlice,Engineer,Active\nBob,Designer,Pending";
        let mut f = std::fs::File::create(&file_path).unwrap();
        f.write_all(csv_data.as_bytes()).unwrap();

        let mut cfg = ConnectorConfig::default();
        cfg.provider = "spreadsheet".to_string();
        cfg.path = Some(file_path.to_str().unwrap().to_string());
        cfg.has_header_row = Some(true);

        let conn = SpreadsheetConnector::new("sheet-local".to_string(), cfg).unwrap();
        let artifacts = conn.fetch_modified(None).await.unwrap();

        assert_eq!(artifacts.len(), 3); // 1 workbook + 2 rows
        assert!(artifacts.iter().any(|a| a.title.contains("data.csv [Row 1]")));
        assert!(artifacts.iter().any(|a| a.body.contains("Name: Alice")));
    }

    #[test]
    fn test_transform_google_sheets_url() {
        let input1 = "https://docs.google.com/spreadsheets/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/edit#gid=0";
        let expected1 = "https://docs.google.com/spreadsheets/d/1BxiMVs0XRA5nFMdKvBdBZjgmUUqptlbs74OgvE2upms/export?format=csv&gid=0";
        assert_eq!(transform_google_sheets_url(input1), expected1);

        let input2 = "https://docs.google.com/spreadsheets/d/abc123xyz/edit";
        let expected2 = "https://docs.google.com/spreadsheets/d/abc123xyz/export?format=csv";
        assert_eq!(transform_google_sheets_url(input2), expected2);

        let input3 = "https://example.com/data.csv";
        assert_eq!(transform_google_sheets_url(input3), input3);
    }
}
