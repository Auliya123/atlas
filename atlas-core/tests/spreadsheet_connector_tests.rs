use atlas_core::{
    ArtifactKind, ConnectorConfig, Storage, SpreadsheetConnector, Connector, KnowledgeArtifact,
};
use chrono::Utc;
use tempfile::{tempdir, NamedTempFile};
use std::io::Write;

#[test]
fn test_spreadsheet_config_deserialization() {
    let toml_content = r#"
        [[connectors]]
        type = "spreadsheet"
        path = "data/requirements.csv"
        token = "ya29.a0_google_token"
        enabled = true
        has_header_row = true
        max_rows_per_sheet = 5000
    "#;

    #[derive(serde::Deserialize)]
    struct Wrapper {
        connectors: Vec<ConnectorConfig>,
    }

    let parsed: Wrapper = toml::from_str(toml_content).unwrap();
    assert_eq!(parsed.connectors.len(), 1);
    let conn = &parsed.connectors[0];
    assert_eq!(conn.provider, "spreadsheet");
    assert_eq!(conn.path.as_deref(), Some("data/requirements.csv"));
    assert_eq!(conn.api_token.as_deref(), Some("ya29.a0_google_token"));
    assert_eq!(conn.has_header_row, Some(true));
    assert_eq!(conn.max_rows_per_sheet, Some(5000));
}

#[tokio::test]
async fn test_spreadsheet_parsing_and_storage_pipeline() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let csv_path = dir.path().join("matrix.csv");
    let csv_content = "Requirement,Owner,Status\nREQ-01,Alice,Approved\nREQ-02,Bob,Pending";

    let mut f = std::fs::File::create(&csv_path)?;
    f.write_all(csv_content.as_bytes())?;

    let mut cfg = ConnectorConfig::default();
    cfg.provider = "spreadsheet".to_string();
    cfg.path = Some(csv_path.to_str().unwrap().to_string());
    cfg.has_header_row = Some(true);

    let conn = SpreadsheetConnector::new("sheet-inst".to_string(), cfg)?;
    let artifacts = conn.fetch_modified(None).await?;

    assert_eq!(artifacts.len(), 3); // 1 Workbook + 2 Rows
    assert!(artifacts.iter().any(|a| a.kind == ArtifactKind::Document));
    assert!(artifacts.iter().any(|a| a.body.contains("Requirement: REQ-01")));

    let db_path = dir.path().join("test_sheet.db");
    let storage = Storage::new(&db_path)?;
    storage.upsert_artifacts_batch(&artifacts)?;

    let search_results = storage.search_fts("Alice", None, None, None, 10)?;
    assert!(!search_results.is_empty(), "FTS5 search should find spreadsheet row artifacts");

    Ok(())
}

#[test]
fn test_tab_classification_scoring() {
    let headers = vec![
        "story_id".to_string(),
        "title".to_string(),
        "acceptance_criteria".to_string(),
    ];
    let sample_rows = vec![
        vec!["US-101".to_string(), "User Login".to_string(), "Must log in via OAuth".to_string()],
    ];

    // High confidence User Story tab
    let result = SpreadsheetConnector::classify_tab("User Stories", &headers, &sample_rows, Some(0.85));
    assert!(result.score >= 0.85);
    assert!(!result.needs_review);
    assert_eq!(result.target_kind, ArtifactKind::UserStory);

    // High confidence Requirements tab
    let req_headers = vec!["requirement_id".to_string(), "description".to_string()];
    let req_samples = vec![vec!["BR01".to_string(), "System must be secure".to_string()]];
    let req_result = SpreadsheetConnector::classify_tab("Requirements PRD", &req_headers, &req_samples, Some(0.85));
    assert!(req_result.score >= 0.85);
    assert!(!req_result.needs_review);
    assert_eq!(req_result.target_kind, ArtifactKind::Requirement);

    // Low confidence / Penalty tab (Sprint Retro Notes)
    let retro_headers = vec!["notes".to_string(), "owner".to_string()];
    let retro_samples = vec![vec!["Great sprint".to_string(), "Alice".to_string()]];
    let retro_result = SpreadsheetConnector::classify_tab("Sprint Retro Notes", &retro_headers, &retro_samples, Some(0.85));
    assert!(retro_result.score < 0.85);
    assert!(retro_result.needs_review);
}

#[test]
fn test_regex_id_parser() {
    let parsed_br = SpreadsheetConnector::parse_requirement_id("BR01").unwrap();
    assert_eq!(parsed_br.prefix, "BR");
    assert_eq!(parsed_br.number, 1);
    assert_eq!(parsed_br.raw_id, "BR01");
    assert_eq!(parsed_br.target_kind, ArtifactKind::Requirement);

    let parsed_us = SpreadsheetConnector::parse_requirement_id("US-101").unwrap();
    assert_eq!(parsed_us.prefix, "US");
    assert_eq!(parsed_us.number, 101);
    assert_eq!(parsed_us.raw_id, "US101");
    assert_eq!(parsed_us.target_kind, ArtifactKind::UserStory);

    let parsed_sr = SpreadsheetConnector::parse_requirement_id("SR_999").unwrap();
    assert_eq!(parsed_sr.prefix, "SR");
    assert_eq!(parsed_sr.number, 999);

    let parsed_story = SpreadsheetConnector::parse_requirement_id("STORY-402").unwrap();
    assert_eq!(parsed_story.prefix, "STORY");
    assert_eq!(parsed_story.number, 402);
    assert_eq!(parsed_story.target_kind, ArtifactKind::UserStory);

    assert!(SpreadsheetConnector::parse_requirement_id("random text").is_none());
    assert!(SpreadsheetConnector::parse_requirement_id("12345").is_none());
}

#[test]
fn test_multi_id_delimiter_splitting() {
    let text = "SR01, SR02 & BR05 / US-101";
    let split = SpreadsheetConnector::split_multi_ids(text);

    let raw_ids: Vec<String> = split.into_iter().map(|p| p.raw_id).collect();
    assert_eq!(raw_ids, vec!["SR01", "SR02", "BR05", "US101"]);
}

#[test]
fn test_header_collapse() {
    let rows = vec![
        vec!["Customer".to_string(), "Customer".to_string(), "System".to_string()],
        vec!["Name".to_string(), "Email".to_string(), "Status".to_string()],
    ];
    let collapsed = SpreadsheetConnector::collapse_headers(&rows);
    assert_eq!(collapsed, vec!["customer_name", "customer_email", "system_status"]);
}

#[test]
fn test_storage_temporal_audit_trail() {
    let tmp_file = NamedTempFile::new().unwrap();
    let storage = Storage::new(tmp_file.path()).unwrap();

    let now = Utc::now();
    let mut art = KnowledgeArtifact {
        id: "art_1".to_string(),
        kind: ArtifactKind::Requirement,
        title: "BR01: Payment Gateway Security".to_string(),
        summary: None,
        body: "Initial description".to_string(),
        provider: "spreadsheet".to_string(),
        source_id: "BR01".to_string(),
        source_url: "file://prd.xlsx".to_string(),
        repository: None,
        tags: vec!["requirement".to_string()],
        relationships: Vec::new(),
        created_at: Some(now),
        updated_at: now,
        synced_at: now,
        checksum: "cs1".to_string(),
        metadata: serde_json::json!({}),
    };

    // Insert version 1
    storage.upsert_artifact(&art).unwrap();

    let history_v1 = storage.get_artifact_history("art_1").unwrap();
    assert_eq!(history_v1.len(), 1);
    assert_eq!(history_v1[0].version, 1);
    assert_eq!(history_v1[0].snapshot_body, "Initial description");
    assert!(history_v1[0].valid_to.is_none());

    // Update version 2
    let now_v2 = now + chrono::Duration::hours(1);
    art.body = "Updated description with SSL 3.0 requirements".to_string();
    art.checksum = "cs2".to_string();
    art.updated_at = now_v2;

    storage.upsert_artifact(&art).unwrap();

    let history_v2 = storage.get_artifact_history("art_1").unwrap();
    assert_eq!(history_v2.len(), 2);
    // Ordered DESC by version: index 0 is v2, index 1 is v1
    assert_eq!(history_v2[0].version, 2);
    assert_eq!(history_v2[0].snapshot_body, "Updated description with SSL 3.0 requirements");
    assert!(history_v2[0].valid_to.is_none());

    assert_eq!(history_v2[1].version, 1);
    assert!(history_v2[1].valid_to.is_some());
}
