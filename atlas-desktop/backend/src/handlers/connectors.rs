use crate::state::AppState;
use atlas_core::ConnectorConfig;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{Html, IntoResponse},
    Json,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct ConnectorItemResponse {
    pub id: String,
    pub provider: String,
    pub instance_url: String,
    pub email: String,
    pub projects: Vec<String>,
    pub spaces: Vec<String>,
    pub repos: Vec<String>,
    pub sheet_ids: Vec<String>,
    pub tab_filter: Vec<String>,
    pub path: Option<String>,
    pub paths: Vec<String>,
    pub glob_patterns: Vec<String>,
    pub last_synced_at: Option<String>,
}

#[derive(Deserialize)]
pub struct JiraConfigPayload {
    pub id: String,
    pub instance_url: String,
    pub email: String,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub projects: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct ConfluenceConfigPayload {
    pub id: String,
    pub instance_url: String,
    pub email: String,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub spaces: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct GithubConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub repos: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct MarkdownConfigPayload {
    pub id: String,
    pub path: Option<String>,
    pub paths: Option<Vec<String>>,
    pub glob_patterns: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct LocalGitConfigPayload {
    pub id: String,
    pub path: Option<String>,
    pub paths: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct ClickupConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub workspace: Option<String>,
    pub spaces: Option<Vec<String>>,
    pub lists: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct LinearConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub workspace: Option<String>,
    pub teams: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct GitlabConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub projects: Option<Vec<String>>,
    pub ssl_cert_path: Option<String>,
}

#[derive(Deserialize)]
pub struct OpenapiConfigPayload {
    pub id: String,
    pub path: Option<String>,
    pub paths: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct AzureDevopsConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub organization: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub projects: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct BitbucketConfigPayload {
    pub id: String,
    pub instance_url: Option<String>,
    pub workspace: Option<String>,
    pub email: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
}

#[derive(Deserialize)]
pub struct FigmaConfigPayload {
    pub id: String,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub file_keys: Option<Vec<String>>,
    pub parse_depth: Option<usize>,
}

#[derive(Deserialize)]
pub struct NotionConfigPayload {
    pub id: String,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub database_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct AsanaConfigPayload {
    pub id: String,
    pub workspace: Option<String>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub projects: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct SpreadsheetConfigPayload {
    pub id: String,
    pub path: Option<String>,
    pub paths: Option<Vec<String>>,
    pub api_token: Option<String>,
    pub api_token_env: Option<String>,
    pub service_account_file: Option<String>,
    pub has_header_row: Option<bool>,
    pub max_rows_per_sheet: Option<usize>,
    /// Optional tab-name substrings to include (e.g. ["requirement", "story"]).
    /// When omitted or empty, all tabs are ingested.
    pub tab_filter: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct ValidatePayload {
    pub provider: String,
    pub instance_url: String,
    pub email: String,
    pub api_token: String,
}

pub async fn list_connectors(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let storage = match state.get_storage() {
        Ok(s) => s,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let mut result = Vec::new();
    for (id, conn_cfg) in &cfg.connectors {
        let last_sync = storage.get_last_sync(id).unwrap_or(None);
        let mut repos = conn_cfg.repos.clone();
        if conn_cfg.provider == "google_sheets" && repos.is_empty() {
            repos = conn_cfg.sheet_ids.clone();
        }

        let sheet_ids = if !conn_cfg.sheet_ids.is_empty() {
            conn_cfg.sheet_ids.clone()
        } else {
            conn_cfg.repos.clone()
        };

        result.push(ConnectorItemResponse {
            id: id.clone(),
            provider: conn_cfg.provider.clone(),
            instance_url: conn_cfg.instance_url.clone(),
            email: conn_cfg.email.clone(),
            projects: conn_cfg.projects.clone(),
            spaces: conn_cfg.spaces.clone(),
            repos,
            sheet_ids,
            tab_filter: conn_cfg.tab_filter.clone(),
            path: conn_cfg.path.clone(),
            paths: conn_cfg.get_paths(),
            glob_patterns: conn_cfg.glob_patterns.clone(),
            last_synced_at: last_sync.map(|d| d.to_rfc3339()),
        });
    }

    (StatusCode::OK, Json(serde_json::json!(result)))
}

pub async fn save_jira_connector(
    State(state): State<AppState>,
    Json(payload): Json<JiraConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let existing = cfg.connectors.get(&payload.id);

    let final_token = match payload.api_token {
        Some(ref t) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => existing.and_then(|e| e.api_token.clone()),
    };

    let final_token_env = match payload.api_token_env {
        Some(ref e) if !e.trim().is_empty() => Some(e.trim().to_string()),
        _ => existing.and_then(|e| e.api_token_env.clone()),
    };

    let final_url = if !payload.instance_url.trim().is_empty() {
        payload.instance_url
    } else {
        existing.map(|e| e.instance_url.clone()).unwrap_or_default()
    };

    let final_email = if !payload.email.trim().is_empty() {
        payload.email
    } else {
        existing.map(|e| e.email.clone()).unwrap_or_default()
    };

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "jira".to_string(),
            instance_url: final_url,
            email: final_email,
            api_token: final_token,
            api_token_env: final_token_env,
            projects: payload.projects.unwrap_or_default(),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

pub async fn save_confluence_connector(
    State(state): State<AppState>,
    Json(payload): Json<ConfluenceConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let existing = cfg.connectors.get(&payload.id);

    let final_token = match payload.api_token {
        Some(ref t) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => existing.and_then(|e| e.api_token.clone()),
    };

    let final_token_env = match payload.api_token_env {
        Some(ref e) if !e.trim().is_empty() => Some(e.trim().to_string()),
        _ => existing.and_then(|e| e.api_token_env.clone()),
    };

    let final_url = if !payload.instance_url.trim().is_empty() {
        payload.instance_url
    } else {
        existing.map(|e| e.instance_url.clone()).unwrap_or_default()
    };

    let final_email = if !payload.email.trim().is_empty() {
        payload.email
    } else {
        existing.map(|e| e.email.clone()).unwrap_or_default()
    };

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "confluence".to_string(),
            instance_url: final_url,
            email: final_email,
            api_token: final_token,
            api_token_env: final_token_env,
            spaces: payload.spaces.unwrap_or_default(),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

pub async fn save_github_connector(
    State(state): State<AppState>,
    Json(payload): Json<GithubConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let existing = cfg.connectors.get(&payload.id);

    let final_token = match payload.api_token {
        Some(ref t) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => existing.and_then(|e| e.api_token.clone()),
    };

    let final_token_env = match payload.api_token_env {
        Some(ref e) if !e.trim().is_empty() => Some(e.trim().to_string()),
        _ => existing.and_then(|e| e.api_token_env.clone()),
    };

    let final_url = match payload.instance_url {
        Some(ref u) if !u.trim().is_empty() => u.clone(),
        _ => existing
            .map(|e| e.instance_url.clone())
            .unwrap_or_else(|| "https://api.github.com".to_string()),
    };

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "github".to_string(),
            instance_url: final_url,
            api_token: final_token,
            api_token_env: final_token_env,
            repos: payload.repos.unwrap_or_default(),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

pub async fn save_clickup_connector(
    State(state): State<AppState>,
    Json(payload): Json<ClickupConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let existing = cfg.connectors.get(&payload.id);

    let final_token = match payload.api_token {
        Some(ref t) if !t.trim().is_empty() => Some(t.trim().to_string()),
        _ => existing.and_then(|e| e.api_token.clone()),
    };

    let final_token_env = match payload.api_token_env {
        Some(ref e) if !e.trim().is_empty() => Some(e.trim().to_string()),
        _ => existing.and_then(|e| e.api_token_env.clone()),
    };

    let final_url = match payload.instance_url {
        Some(ref u) if !u.trim().is_empty() => u.clone(),
        _ => existing
            .map(|e| e.instance_url.clone())
            .unwrap_or_else(|| "https://api.clickup.com/api/v2".to_string()),
    };

    let final_workspace = match payload.workspace {
        Some(ref w) if !w.trim().is_empty() => Some(w.trim().to_string()),
        _ => existing.and_then(|e| e.workspace.clone()),
    };

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "clickup".to_string(),
            instance_url: final_url,
            email: String::new(),
            api_token: final_token,
            api_token_env: final_token_env,
            workspace: final_workspace,
            enabled: Some(true),
            projects: Vec::new(),
            spaces: payload.spaces.unwrap_or_default(),
            repos: Vec::new(),
            lists: payload.lists.unwrap_or_default(),
            path: None,
            paths: Vec::new(),
            glob_patterns: Vec::new(),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

pub async fn save_linear_connector(
    State(state): State<AppState>,
    Json(payload): Json<LinearConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));
    let final_url = payload.instance_url.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| existing.map(|e| e.instance_url.clone()).unwrap_or_else(|| "https://api.linear.app/graphql".to_string()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "linear".to_string(),
            instance_url: final_url,
            api_token: final_token,
            api_token_env: final_token_env,
            workspace: payload.workspace,
            teams: payload.teams.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_gitlab_connector(
    State(state): State<AppState>,
    Json(payload): Json<GitlabConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));
    let final_url = payload.instance_url.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| existing.map(|e| e.instance_url.clone()).unwrap_or_else(|| "https://gitlab.com".to_string()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "gitlab".to_string(),
            instance_url: final_url,
            api_token: final_token,
            api_token_env: final_token_env,
            projects: payload.projects.unwrap_or_default(),
            ssl_cert_path: payload.ssl_cert_path,
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_openapi_connector(
    State(state): State<AppState>,
    Json(payload): Json<OpenapiConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "openapi".to_string(),
            path: payload.path,
            paths: payload.paths.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_azure_devops_connector(
    State(state): State<AppState>,
    Json(payload): Json<AzureDevopsConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));
    let final_url = payload.instance_url.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| existing.map(|e| e.instance_url.clone()).unwrap_or_else(|| "https://dev.azure.com".to_string()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "azure_devops".to_string(),
            instance_url: final_url,
            organization: payload.organization,
            api_token: final_token,
            api_token_env: final_token_env,
            projects: payload.projects.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_bitbucket_connector(
    State(state): State<AppState>,
    Json(payload): Json<BitbucketConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));
    let final_url = payload.instance_url.filter(|u| !u.trim().is_empty()).unwrap_or_else(|| existing.map(|e| e.instance_url.clone()).unwrap_or_else(|| "https://api.bitbucket.org/2.0".to_string()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "bitbucket".to_string(),
            instance_url: final_url,
            workspace: payload.workspace,
            email: payload.email.unwrap_or_default(),
            api_token: final_token,
            api_token_env: final_token_env,
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_figma_connector(
    State(state): State<AppState>,
    Json(payload): Json<FigmaConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "figma".to_string(),
            api_token: final_token,
            api_token_env: final_token_env,
            file_keys: payload.file_keys.unwrap_or_default(),
            parse_depth: payload.parse_depth,
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_notion_connector(
    State(state): State<AppState>,
    Json(payload): Json<NotionConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "notion".to_string(),
            api_token: final_token,
            api_token_env: final_token_env,
            database_ids: payload.database_ids.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_asana_connector(
    State(state): State<AppState>,
    Json(payload): Json<AsanaConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };
    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "asana".to_string(),
            workspace: payload.workspace,
            api_token: final_token,
            api_token_env: final_token_env,
            projects: payload.projects.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn save_spreadsheet_connector(
    State(state): State<AppState>,
    Json(payload): Json<SpreadsheetConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() }))),
    };

    let existing = cfg.connectors.get(&payload.id);
    let final_token = payload.api_token.filter(|t| !t.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token.clone()));
    let final_token_env = payload.api_token_env.filter(|e| !e.trim().is_empty()).or_else(|| existing.and_then(|e| e.api_token_env.clone()));

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "spreadsheet".to_string(),
            path: payload.path,
            paths: payload.paths.unwrap_or_default(),
            api_token: final_token,
            api_token_env: final_token_env,
            service_account_file: payload.service_account_file,
            has_header_row: payload.has_header_row,
            max_rows_per_sheet: payload.max_rows_per_sheet,
            tab_filter: payload.tab_filter.unwrap_or_default(),
            enabled: Some(true),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": err.to_string() })));
    }
    (StatusCode::OK, Json(serde_json::json!({ "success": true, "id": payload.id })))
}

pub async fn validate_credentials(
    Json(payload): Json<ValidatePayload>,
) -> impl IntoResponse {
    let test_cfg = ConnectorConfig {
        provider: payload.provider.clone(),
        instance_url: payload.instance_url,
        email: payload.email,
        api_token: Some(payload.api_token),
        ..Default::default()
    };

    let result = match payload.provider.as_str() {
        "jira" => atlas_core::JiraConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "confluence" => atlas_core::ConfluenceConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "github" => atlas_core::GithubConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "clickup" => atlas_core::ClickupConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "linear" => atlas_core::LinearConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "asana" => atlas_core::AsanaConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "azure_devops" => atlas_core::AzureDevopsConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "gitlab" => atlas_core::GitlabConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "bitbucket" => atlas_core::BitbucketConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "openapi" => atlas_core::OpenapiConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "figma" => atlas_core::FigmaConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "notion" => atlas_core::NotionConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "spreadsheet" => atlas_core::SpreadsheetConnector::new("test".to_string(), test_cfg).map(|_| ()),
        "google_sheets" => atlas_core::GoogleSheetsConnector::new("test".to_string(), test_cfg).map(|_| ()),
        _ => Err(anyhow::anyhow!("Unsupported provider")),
    };

    match result {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({ "valid": true, "message": "Credentials structure is valid." })),
        ),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "valid": false, "message": err.to_string() })),
        ),
    }
}

pub async fn save_markdown_connector(
    State(state): State<AppState>,
    Json(payload): Json<MarkdownConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let paths_vec = payload.paths.unwrap_or_default();

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "markdown".to_string(),
            path: payload.path,
            paths: paths_vec,
            glob_patterns: payload.glob_patterns.unwrap_or_default(),
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

pub async fn save_local_git_connector(
    State(state): State<AppState>,
    Json(payload): Json<LocalGitConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let paths_vec = payload.paths.unwrap_or_default();

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "local_git".to_string(),
            path: payload.path,
            paths: paths_vec,
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}


pub async fn select_folder() -> impl IntoResponse {
    let path: Option<String> = tokio::task::spawn_blocking(|| {
        #[cfg(target_os = "macos")]
        {
            let output = std::process::Command::new("osascript")
                .arg("-e")
                .arg("POSIX path of (choose folder with prompt \"Select Markdown Directory\")")
                .output();

            if let Ok(out) = output {
                if out.status.success() {
                    let res = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !res.is_empty() {
                        return Some(res);
                    }
                }
            }
        }

        #[cfg(target_os = "windows")]
        {
            let output = std::process::Command::new("powershell")
                .arg("-Command")
                .arg("Add-Type -AssemblyName System.windows.forms; $f = New-Object System.Windows.Forms.FolderBrowserDialog; if ($f.ShowDialog() -eq 'OK') { $f.SelectedPath }")
                .output();

            if let Ok(out) = output {
                if out.status.success() {
                    let res = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !res.is_empty() {
                        return Some(res);
                    }
                }
            }
        }

        None
    })
    .await
    .unwrap_or(None);

    if let Some(p) = path {
        (
            StatusCode::OK,
            Json(serde_json::json!({ "success": true, "path": p })),
        )
    } else {
        (
            StatusCode::OK,
            Json(serde_json::json!({ "success": false, "path": null })),
        )
    }
}

#[derive(Deserialize)]
pub struct DeleteConnectorPayload {
    pub id: String,
    pub clear_data: Option<bool>,
}

pub async fn delete_connector(
    State(state): State<AppState>,
    Json(payload): Json<DeleteConnectorPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            );
        }
    };

    let conn_cfg = cfg.connectors.remove(&payload.id);

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    let mut cleared_count = 0;
    if payload.clear_data.unwrap_or(true) {
        if let Ok(storage) = state.get_storage() {
            let provider_opt = conn_cfg.as_ref().map(|c| c.provider.as_str());
            let repos = conn_cfg.as_ref().map(|c| c.repos.clone()).unwrap_or_default();
            cleared_count = storage
                .clear_connector_data(&payload.id, provider_opt, &repos)
                .unwrap_or(0);
        }
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "success": true,
            "id": payload.id,
            "cleared_artifacts": cleared_count
        })),
    )
}

#[derive(Deserialize)]
pub struct GoogleSheetsConfigPayload {
    pub id: String,
    pub provider: Option<String>,
    pub email: Option<String>,
    pub sheet_ids: Option<Vec<String>>,
    pub tab_filter: Option<Vec<String>>,
    pub auth_type: Option<String>,
    pub service_account_key: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub refresh_token: Option<String>,
    pub confidence_threshold: Option<f64>,
    pub allow_override: Option<bool>,
}

#[derive(Serialize)]
pub struct GoogleAccountItem {
    pub email: String,
    pub is_default: bool,
}

pub async fn get_google_accounts(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let mut accounts_map = std::collections::HashSet::new();
    for conn_cfg in cfg.connectors.values() {
        if conn_cfg.provider == "google_sheets" && !conn_cfg.email.is_empty() {
            accounts_map.insert(conn_cfg.email.clone());
        }
    }

    let mut is_first = true;
    let mut accounts: Vec<GoogleAccountItem> = Vec::new();
    for email in accounts_map {
        accounts.push(GoogleAccountItem {
            email,
            is_default: is_first,
        });
        is_first = false;
    }

    (StatusCode::OK, Json(serde_json::json!(accounts)))
}

pub async fn save_google_sheets_connector(
    State(state): State<AppState>,
    Json(payload): Json<GoogleSheetsConfigPayload>,
) -> impl IntoResponse {
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
        }
    };

    let existing = cfg.connectors.get(&payload.id);

    let auth_type = payload
        .auth_type
        .filter(|t| !t.trim().is_empty())
        .or_else(|| existing.and_then(|e| e.auth_type.clone()))
        .unwrap_or_else(|| "oauth".to_string());

    let email = payload
        .email
        .filter(|e| !e.trim().is_empty())
        .or_else(|| existing.map(|e| e.email.clone()))
        .unwrap_or_default();

    let sheet_ids = payload.sheet_ids.unwrap_or_else(|| existing.map(|e| e.sheet_ids.clone()).unwrap_or_default());

    // Validation: Reject submission if connector ID already exists with DIFFERENT sheet IDs
    if let Some(existing_conn) = existing {
        if existing_conn.provider == "google_sheets" && !existing_conn.sheet_ids.is_empty() {
            let mut existing_sorted = existing_conn.sheet_ids.clone();
            let mut new_sorted = sheet_ids.clone();
            existing_sorted.sort();
            new_sorted.sort();

            if existing_sorted != new_sorted {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error": format!("Connector ID '{}' already exists with different Google Sheet ID(s). To connect a different Google Sheet, please use a new unique Connector ID.", payload.id)
                    })),
                );
            }
        }
    }

    let tab_filter = payload.tab_filter.unwrap_or_else(|| existing.map(|e| e.tab_filter.clone()).unwrap_or_default());

    let service_account_key = payload
        .service_account_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| existing.and_then(|e| e.service_account_key.clone()));

    // Auto-resolve OAuth credentials from any existing google_sheets connector in config
    let (found_access, found_refresh, found_client_id, found_client_secret) = {
        let mut fa = None;
        let mut fr = None;
        let mut fc_id = None;
        let mut fc_sec = None;

        for c in cfg.connectors.values() {
            if c.provider == "google_sheets" {
                if fa.is_none() && c.access_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
                    fa = c.access_token.clone();
                }
                if fr.is_none() && c.refresh_token.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
                    fr = c.refresh_token.clone();
                }
                if fc_id.is_none() && c.client_id.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
                    fc_id = c.client_id.clone();
                }
                if fc_sec.is_none() && c.client_secret.as_ref().map(|t| !t.trim().is_empty()).unwrap_or(false) {
                    fc_sec = c.client_secret.clone();
                }
            }
        }
        (fa, fr, fc_id, fc_sec)
    };

    let client_id = payload
        .client_id
        .filter(|c| !c.trim().is_empty())
        .or_else(|| existing.and_then(|e| e.client_id.clone()))
        .or(found_client_id);

    let client_secret = payload
        .client_secret
        .filter(|c| !c.trim().is_empty())
        .or_else(|| existing.and_then(|e| e.client_secret.clone()))
        .or(found_client_secret);

    let refresh_token = payload
        .refresh_token
        .filter(|r| !r.trim().is_empty())
        .or_else(|| existing.and_then(|e| e.refresh_token.clone()))
        .or(found_refresh);

    let confidence_threshold = payload.confidence_threshold.or_else(|| existing.and_then(|e| e.confidence_threshold));
    let access_token = existing.and_then(|e| e.access_token.clone()).or(found_access);

    cfg.connectors.insert(
        payload.id.clone(),
        ConnectorConfig {
            provider: "google_sheets".to_string(),
            email,
            sheet_ids,
            tab_filter,
            service_account_key,
            auth_type: Some(auth_type),
            client_id,
            client_secret,
            refresh_token,
            access_token,
            confidence_threshold,
            ..Default::default()
        },
    );

    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        );
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "success": true, "id": payload.id })),
    )
}

#[derive(Deserialize)]
pub struct OAuthStartParams {
    pub id: Option<String>,
    pub client_id: Option<String>,
}

pub async fn start_google_oauth(
    State(state): State<AppState>,
    Query(params): Query<OAuthStartParams>,
) -> impl IntoResponse {
    let id = params.id.unwrap_or_else(|| "gsheets-main".to_string());
    let cfg = state.load_config().ok();

    let client_id = params
        .client_id
        .filter(|c| !c.trim().is_empty())
        .or_else(|| cfg.as_ref().and_then(|c| c.connectors.get(&id)).and_then(|conn| conn.client_id.clone()))
        .or_else(|| {
            cfg.as_ref().and_then(|c| {
                c.connectors.values().find_map(|conn| {
                    if conn.provider == "google_sheets" {
                        conn.client_id.as_ref().filter(|id| !id.trim().is_empty()).cloned()
                    } else {
                        None
                    }
                })
            })
        })
        .or_else(|| std::env::var("GOOGLE_CLIENT_ID").ok())
        .unwrap_or_default();

    if client_id.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Google Client ID is missing. Please export GOOGLE_CLIENT_ID in your environment or set client_id in ~/.config/atlas/config.toml."
            })),
        );
    }

    let redirect_uri = "http://localhost:5173/api/connectors/google/oauth/callback";
    let scope = "https://www.googleapis.com/auth/spreadsheets.readonly https://www.googleapis.com/auth/userinfo.email";

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}",
        urlencode(&client_id),
        urlencode(redirect_uri),
        urlencode(scope),
        urlencode(&id)
    );

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "auth_url": auth_url,
            "id": id
        })),
    )
}

#[derive(Deserialize)]
pub struct OAuthCallbackParams {
    pub code: String,
    pub state: Option<String>,
}

pub async fn handle_google_oauth_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallbackParams>,
) -> impl IntoResponse {
    let id = params.state.unwrap_or_else(|| "gsheets-main".to_string());
    let mut cfg = match state.load_config() {
        Ok(c) => c,
        Err(err) => return Html(format!("<h3>Error loading config: {}</h3>", err)),
    };

    let existing = cfg.connectors.get(&id).cloned();
    let client_id = existing
        .as_ref()
        .and_then(|e| e.client_id.clone())
        .or_else(|| {
            cfg.connectors.values().find_map(|conn| {
                if conn.provider == "google_sheets" {
                    conn.client_id.as_ref().filter(|id| !id.trim().is_empty()).cloned()
                } else {
                    None
                }
            })
        })
        .or_else(|| std::env::var("GOOGLE_CLIENT_ID").ok())
        .unwrap_or_default();

    let client_secret = existing
        .as_ref()
        .and_then(|e| e.client_secret.clone())
        .or_else(|| {
            cfg.connectors.values().find_map(|conn| {
                if conn.provider == "google_sheets" {
                    conn.client_secret.as_ref().filter(|s| !s.trim().is_empty()).cloned()
                } else {
                    None
                }
            })
        })
        .or_else(|| std::env::var("GOOGLE_CLIENT_SECRET").ok())
        .unwrap_or_default();

    let redirect_uri = "http://localhost:5173/api/connectors/google/oauth/callback";

    let token_params = [
        ("code", params.code.as_str()),
        ("client_id", client_id.as_str()),
        ("client_secret", client_secret.as_str()),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code"),
    ];

    let req_client = reqwest::Client::new();
    let res = match req_client.post("https://oauth2.googleapis.com/token").form(&token_params).send().await {
        Ok(r) => r,
        Err(err) => return Html(format!("<h3>Error connecting to Google OAuth endpoint: {}</h3>", err)),
    };

    if !res.status().is_success() {
        let err_text = res.text().await.unwrap_or_default();
        return Html(format!("<h3>Google OAuth Error: {}</h3>", err_text));
    }

    #[derive(Deserialize)]
    struct TokenResp {
        access_token: String,
        refresh_token: Option<String>,
    }

    let token_data: TokenResp = match res.json().await {
        Ok(t) => t,
        Err(err) => return Html(format!("<h3>Error parsing Google Token response: {}</h3>", err)),
    };

    // Fetch logged in user email from Google UserInfo API
    #[derive(Deserialize)]
    struct UserInfoResp {
        email: Option<String>,
    }

    let mut user_email = String::new();
    if let Ok(info_res) = req_client
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .header("Authorization", format!("Bearer {}", token_data.access_token))
        .send()
        .await
    {
        if let Ok(info) = info_res.json::<UserInfoResp>().await {
            if let Some(e) = info.email {
                user_email = e;
            }
        }
    }

    let refresh_token = token_data
        .refresh_token
        .or_else(|| existing.as_ref().and_then(|e| e.refresh_token.clone()));

    let mut conn_cfg = existing.unwrap_or_else(|| ConnectorConfig {
        provider: "google_sheets".to_string(),
        ..Default::default()
    });

    conn_cfg.provider = "google_sheets".to_string();
    conn_cfg.auth_type = Some("oauth".to_string());
    if !user_email.is_empty() {
        conn_cfg.email = user_email.clone();
    }
    conn_cfg.access_token = Some(token_data.access_token);
    if let Some(rt) = refresh_token {
        conn_cfg.refresh_token = Some(rt);
    }
    if !client_id.is_empty() {
        conn_cfg.client_id = Some(client_id);
    }
    if !client_secret.is_empty() {
        conn_cfg.client_secret = Some(client_secret);
    }

    cfg.connectors.insert(id.clone(), conn_cfg);
    if let Err(err) = cfg.save_to_path(&state.config_path) {
        return Html(format!("<h3>Error saving configuration: {}</h3>", err));
    }

    let html_content = format!(r#"
        <!DOCTYPE html>
        <html>
        <head>
            <title>Authentication Successful</title>
            <style>
                body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; display: flex; align-items: center; justify-content: center; height: 100vh; margin: 0; background: #0f172a; color: #f8fafc; }}
                .card {{ background: #1e293b; padding: 2rem; border-radius: 1rem; text-align: center; border: 1px solid #334155; max-width: 400px; }}
                h2 {{ color: #10b981; margin-top: 0; }}
                p {{ color: #94a3b8; font-size: 0.95rem; }}
                .email {{ color: #38bdf8; font-weight: 600; font-mono; }}
            </style>
        </head>
        <body>
            <div class="card">
                <h2>✓ Authentication Successful!</h2>
                <p>Google Sheets connector has been authorized for <span class="email">{}</span>. You may close this window and return to Atlas Desktop.</p>
            </div>
            <script>
                if (window.opener) {{
                    window.opener.postMessage({{ type: 'GOOGLE_OAUTH_SUCCESS', email: '{}' }}, '*');
                }}
                setTimeout(() => window.close(), 2500);
            </script>
        </body>
        </html>
    "#, user_email, user_email);

    Html(html_content)
}

fn urlencode(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            _ => format!("%{:02X}", c as u32),
        })
        .collect()
}
