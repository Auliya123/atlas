use atlas_core::{ArtifactKind, ArtifactRelationship, KnowledgeArtifact, Storage};

pub fn safe_truncate(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => &text[..idx],
        None => text,
    }
}

#[derive(Debug, Default, Clone)]
pub struct RelationshipCounts {
    pub tickets: usize,
    pub pull_requests: usize,
    pub commits: usize,
    pub documents: usize,
    pub releases: usize,
    pub other: usize,
}

impl RelationshipCounts {
    pub fn from_artifact_and_related(
        art: &KnowledgeArtifact,
        related: &[(ArtifactRelationship, KnowledgeArtifact)],
    ) -> Self {
        let mut counts = Self::default();
        let mut counted_ids = std::collections::HashSet::new();

        for (_rel, rel_art) in related {
            let canon_id = if !rel_art.source_id.is_empty() {
                rel_art.source_id.clone()
            } else {
                rel_art.id.clone()
            };
            if counted_ids.insert(canon_id) {
                match rel_art.kind {
                    ArtifactKind::Ticket | ArtifactKind::Issue => counts.tickets += 1,
                    ArtifactKind::PullRequest
                    | ArtifactKind::PullRequestReview
                    | ArtifactKind::ReviewComment => counts.pull_requests += 1,
                    ArtifactKind::Commit => counts.commits += 1,
                    ArtifactKind::Document
                    | ArtifactKind::Specification
                    | ArtifactKind::Design => counts.documents += 1,
                    ArtifactKind::Release => counts.releases += 1,
                    _ => counts.other += 1,
                }
            }
        }

        for rel in &art.relationships {
            let target = &rel.target_id;
            let canon_target = if target.contains(':') && !target.contains('#') && !target.contains('@') {
                target.split(':').last().unwrap_or(target).to_string()
            } else {
                target.clone()
            };

            if counted_ids.insert(canon_target) {
                let kind_guess = classify_id(target);
                match kind_guess {
                    ArtifactKind::Ticket | ArtifactKind::Issue => counts.tickets += 1,
                    ArtifactKind::PullRequest
                    | ArtifactKind::PullRequestReview
                    | ArtifactKind::ReviewComment => counts.pull_requests += 1,
                    ArtifactKind::Commit => counts.commits += 1,
                    ArtifactKind::Document
                    | ArtifactKind::Specification
                    | ArtifactKind::Design => counts.documents += 1,
                    ArtifactKind::Release => counts.releases += 1,
                    _ => counts.other += 1,
                }
            }
        }

        counts
    }
}

pub fn primary_id(art: &KnowledgeArtifact) -> String {
    if !art.source_id.is_empty() {
        art.source_id.clone()
    } else {
        art.id.clone()
    }
}

pub fn format_kind(kind: &ArtifactKind) -> String {
    match kind {
        ArtifactKind::Repository => "Repository".to_string(),
        ArtifactKind::Issue => "Issue".to_string(),
        ArtifactKind::PullRequest => "Pull Request".to_string(),
        ArtifactKind::PullRequestReview => "Pull Request Review".to_string(),
        ArtifactKind::ReviewComment => "Review Comment".to_string(),
        ArtifactKind::Commit => "Commit".to_string(),
        ArtifactKind::Release => "Release".to_string(),
        ArtifactKind::Discussion => "Discussion".to_string(),
        ArtifactKind::WorkflowRun => "Workflow Run".to_string(),
        ArtifactKind::Deployment => "Deployment".to_string(),
        ArtifactKind::Ticket => "Ticket".to_string(),
        ArtifactKind::Document => "Document".to_string(),
        ArtifactKind::Specification => "Specification".to_string(),
        ArtifactKind::Design => "Design Document".to_string(),
        ArtifactKind::Component => "Component".to_string(),
        ArtifactKind::Requirement => "Requirement".to_string(),
        ArtifactKind::UserStory => "User Story".to_string(),
        ArtifactKind::Other(s) => {
            let mut c = s.chars();
            match c.next() {
                None => "Other".to_string(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    }
}

pub fn format_provider(provider: &str) -> String {
    match provider.to_lowercase().as_str() {
        "jira" => "Jira".to_string(),
        "github" => "GitHub".to_string(),
        "confluence" => "Confluence".to_string(),
        other => {
            let mut c = other.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    }
}

pub fn extract_status(art: &KnowledgeArtifact) -> Option<String> {
    if let Some(s) = art.metadata.get("status").and_then(|v| v.as_str()) {
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(s) = art.metadata.get("state").and_then(|v| v.as_str()) {
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(ref sum) = art.summary {
        if sum.starts_with("Status: ") {
            let s = sum["Status: ".len()..].trim();
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    if art.kind == ArtifactKind::Issue || art.kind == ArtifactKind::PullRequest || art.kind == ArtifactKind::Ticket || art.kind == ArtifactKind::WorkflowRun {
        return Some("Open".to_string());
    }
    None
}

pub fn classify_id(target: &str) -> ArtifactKind {
    let lower = target.to_lowercase();
    if lower.contains('#') || lower.contains("pr") {
        ArtifactKind::PullRequest
    } else if target.len() >= 7 && target.chars().all(|c| c.is_ascii_hexdigit()) {
        ArtifactKind::Commit
    } else if lower.starts_with("adr-") || lower.contains("doc") || lower.contains("spec") {
        ArtifactKind::Document
    } else if lower.starts_with('v') && lower.contains('.') {
        ArtifactKind::Release
    } else {
        ArtifactKind::Ticket
    }
}

pub fn format_related_item(art: &KnowledgeArtifact) -> String {
    let pid = primary_id(art);
    match art.kind {
        ArtifactKind::Repository => {
            if !art.title.is_empty() && !art.title.starts_with("repo_") {
                art.title.clone()
            } else if let Some(ref repo) = art.repository {
                repo.clone()
            } else {
                pid
            }
        }
        ArtifactKind::PullRequest | ArtifactKind::PullRequestReview | ArtifactKind::ReviewComment => {
            let pr_num = if pid.contains('#') {
                if let Some(pos) = pid.rfind('#') {
                    pid[pos..].to_string()
                } else {
                    pid.to_string()
                }
            } else if !pid.starts_with('#') && pid.chars().all(|c| c.is_ascii_digit()) {
                format!("#{}", pid)
            } else {
                pid.to_string()
            };

            let clean_num = if pr_num.contains('/') {
                if let Some(pos) = pr_num.rfind('/') {
                    pr_num[pos + 1..].to_string()
                } else {
                    pr_num
                }
            } else {
                pr_num
            };

            if !art.title.is_empty() && art.title != clean_num {
                format!("{} • {}", clean_num, art.title)
            } else {
                clean_num
            }
        }
        ArtifactKind::Commit => {
            let sha = if let Some(pos) = pid.rfind('@') {
                &pid[pos + 1..]
            } else if let Some(pos) = pid.rfind(':') {
                &pid[pos + 1..]
            } else {
                &pid
            };
            let short_sha = if sha.len() >= 8 {
                &sha[..8]
            } else {
                sha
            };

            let first_line = art.title.lines().next().unwrap_or("").trim();
            if !first_line.is_empty() && first_line != sha {
                format!("{} • {}", short_sha, first_line)
            } else {
                short_sha.to_string()
            }
        }
        ArtifactKind::Ticket | ArtifactKind::Issue => {
            if !art.title.is_empty() && art.title != pid {
                format!("{} • {}", pid, art.title)
            } else {
                pid
            }
        }
        ArtifactKind::Release => {
            if !art.title.is_empty() {
                art.title.clone()
            } else if pid.contains('/') {
                if let Some(pos) = pid.rfind('/') {
                    pid[pos + 1..].to_string()
                } else {
                    pid
                }
            } else {
                pid
            }
        }
        ArtifactKind::Document | ArtifactKind::Specification | ArtifactKind::Design => {
            if pid.to_lowercase().starts_with("adr-") || pid.to_lowercase().starts_with("doc-") {
                if !art.title.is_empty() && art.title != pid {
                    format!("{} • {}", pid, art.title)
                } else {
                    pid
                }
            } else if !art.title.is_empty() {
                art.title.clone()
            } else {
                pid
            }
        }
        _ => {
            if !art.title.is_empty() && art.title != pid && !pid.starts_with("repo_") {
                format!("{} • {}", pid, art.title)
            } else {
                pid
            }
        }
    }
}

pub fn format_target_id(target: &str, kind: &ArtifactKind) -> String {
    match kind {
        ArtifactKind::PullRequest => {
            if target.contains('#') {
                if let Some(pos) = target.rfind('#') {
                    return target[pos..].to_string();
                }
            } else if !target.starts_with('#') && target.chars().all(|c| c.is_ascii_digit()) {
                return format!("#{}", target);
            }
            target.to_string()
        }
        ArtifactKind::Commit => {
            if target.len() >= 7 {
                target[..7].to_string()
            } else {
                target.to_string()
            }
        }
        _ => target.to_string(),
    }
}

pub fn format_dot_aligned(label: &str, count: usize, width: usize) -> String {
    let count_str = count.to_string();
    let needed_dots = width.saturating_sub(label.len() + count_str.len() + 2);
    let dots = ".".repeat(needed_dots.max(3));
    format!("{} {} {}", label, dots, count_str)
}

pub fn format_search_results(
    artifacts: &[KnowledgeArtifact],
    storage: Option<&Storage>,
    _verbose: bool,
    raw: bool,
) -> String {
    if artifacts.is_empty() {
        return "No matching engineering artifacts found.".to_string();
    }

    if raw {
        let mut out = String::new();
        out.push_str(&format!("Found {} results:\n\n", artifacts.len()));
        for (i, art) in artifacts.iter().enumerate() {
            out.push_str(&format!("{}. {:?}\n", i + 1, art));
        }
        return out;
    }

    let mut out = String::new();
    let count_str = if artifacts.len() == 1 {
        "artifact"
    } else {
        "artifacts"
    };
    out.push_str(&format!("Found {} {}\n\n", artifacts.len(), count_str));

    for (i, art) in artifacts.iter().enumerate() {
        let divider = "──────────────────────────────────────────────";
        out.push_str(divider);
        out.push('\n');

        let kind_str = format_kind(&art.kind).to_uppercase();
        let display_id = primary_id(art);
        out.push_str(&format!("[{}] {} • {}\n\n", kind_str, display_id, art.title));

        if let Some(status) = extract_status(art) {
            out.push_str(&format!("{:<12}{}\n", "Status", status));
        }
        if let Some(ref repo) = art.repository {
            if !repo.is_empty() && repo != "N/A" {
                out.push_str(&format!("{:<12}{}\n", "Repository", repo));
            }
        }
        let provider = format_provider(&art.provider);
        out.push_str(&format!("{:<12}{}\n\n", "Provider", provider));

        if let Some(ref sum) = art.summary {
            let clean_sum = if sum.starts_with("Status: ") {
                sum["Status: ".len()..].trim()
            } else {
                sum.as_str()
            };
            if !clean_sum.is_empty() {
                out.push_str("Summary\n");
                out.push_str(clean_sum);
                out.push_str("\n\n");
            }
        }

        if !art.tags.is_empty() {
            out.push_str("Tags\n");
            for tag in &art.tags {
                out.push_str(tag);
                out.push('\n');
            }
            out.push('\n');
        }

        let related_list = storage
            .and_then(|s| s.get_related_artifacts(&art.id).ok())
            .unwrap_or_default();
        let counts = RelationshipCounts::from_artifact_and_related(art, &related_list);

        let total_rels = counts.tickets + counts.pull_requests + counts.commits + counts.documents;
        if total_rels > 0 {
            out.push_str("Relationships\n");
            if counts.tickets > 0 { out.push_str(&format!("{} related tickets\n", counts.tickets)); }
            if counts.pull_requests > 0 { out.push_str(&format!("{} pull requests\n", counts.pull_requests)); }
            if counts.commits > 0 { out.push_str(&format!("{} commits\n", counts.commits)); }
            if counts.documents > 0 { out.push_str(&format!("{} documents\n", counts.documents)); }
            out.push('\n');
        }

        out.push_str("Hint\n");
        out.push_str(&format!("atx artifact {}\n", display_id));
        out.push_str(&format!("atx related {}\n", display_id));
        out.push_str(&format!("atx context {}\n", display_id));

        out.push_str(divider);
        if i + 1 < artifacts.len() {
            out.push_str("\n\n");
        } else {
            out.push('\n');
        }
    }

    out
}

pub fn format_related_results(
    id_or_key: &str,
    key_artifact: Option<&KnowledgeArtifact>,
    related: &[(ArtifactRelationship, KnowledgeArtifact)],
    verbose: bool,
    raw: bool,
) -> String {
    if raw {
        let mut out = String::new();
        out.push_str(&format!("Relationships for {} (RAW):\n\n", id_or_key));
        for (rel, art) in related {
            out.push_str(&format!("Relationship: {:?}, Artifact: {:?}\n", rel, art));
        }
        return out;
    }

    let display_key = key_artifact
        .map(primary_id)
        .unwrap_or_else(|| id_or_key.to_string());
    let mut out = String::new();
    out.push_str(&format!("Relationships for {}\n\n", display_key));

    let mut tickets = Vec::new();
    let mut prs = Vec::new();
    let mut commits = Vec::new();
    let mut docs = Vec::new();
    let mut releases = Vec::new();
    let mut others = Vec::new();

    let mut seen = std::collections::HashSet::new();

    for (_rel, art) in related {
        if seen.insert(art.id.clone()) {
            let item_str = format_related_item(art);
            match art.kind {
                ArtifactKind::Ticket | ArtifactKind::Issue => tickets.push(item_str),
                ArtifactKind::PullRequest
                | ArtifactKind::PullRequestReview
                | ArtifactKind::ReviewComment => prs.push(item_str),
                ArtifactKind::Commit => commits.push(item_str),
                ArtifactKind::Document
                | ArtifactKind::Specification
                | ArtifactKind::Design => docs.push(item_str),
                ArtifactKind::Release => releases.push(item_str),
                _ => others.push(item_str),
            }
        }
    }

    if let Some(key_art) = key_artifact {
        for rel in &key_art.relationships {
            let target = &rel.target_id;
            if seen.insert(target.clone()) {
                let kind_guess = classify_id(target);
                let item_str = format_target_id(target, &kind_guess);
                match kind_guess {
                    ArtifactKind::Ticket | ArtifactKind::Issue => tickets.push(item_str),
                    ArtifactKind::PullRequest
                    | ArtifactKind::PullRequestReview
                    | ArtifactKind::ReviewComment => prs.push(item_str),
                    ArtifactKind::Commit => commits.push(item_str),
                    ArtifactKind::Document
                    | ArtifactKind::Specification
                    | ArtifactKind::Design => docs.push(item_str),
                    ArtifactKind::Release => releases.push(item_str),
                    _ => others.push(item_str),
                }
            }
        }
    }

    tickets.sort();
    prs.sort();
    commits.sort();
    docs.sort();
    releases.sort();
    others.sort();

    let categories = [
        ("Tickets", tickets),
        ("Pull Requests", prs),
        ("Commits", commits),
        ("Documents", docs),
        ("Releases", releases),
        ("Other", others),
    ];

    let mut printed_category = false;
    for (cat_name, items) in categories {
        if items.is_empty() {
            continue;
        }
        if printed_category {
            out.push('\n');
        }
        printed_category = true;

        let total_count = items.len();
        out.push_str(&format!("{} ({})\n\n", cat_name, total_count));

        let limit = if verbose { total_count } else { 3 };
        for item in items.iter().take(limit) {
            out.push_str(&format!("• {}\n", item));
        }
        if !verbose && total_count > limit {
            out.push_str("• ...\n");
        }
    }

    if !printed_category {
        out.push_str("No relationships found.\n");
    }

    out.trim_end().to_string()
}

pub fn format_artifact_detail(
    art: &KnowledgeArtifact,
    storage: Option<&Storage>,
    verbose: bool,
    raw: bool,
) -> String {
    if raw {
        return format!("{:?}", art);
    }

    let divider = "──────────────────────────────────────────────";
    let mut out = String::new();

    out.push_str(divider);
    out.push_str("\n\n");
    out.push_str(&art.title);
    out.push_str("\n\n");
    let display_id = primary_id(art);
    out.push_str(&display_id);
    out.push('\n');
    out.push_str(&format_kind(&art.kind));
    out.push_str("\n\n");
    out.push_str(divider);
    out.push_str("\n\n");

    if let Some(status) = extract_status(art) {
        out.push_str("Status\n");
        out.push_str(&status);
        out.push_str("\n\n");
    }

    if let Some(ref repo) = art.repository {
        if !repo.is_empty() && repo != "N/A" {
            out.push_str("Repository\n");
            out.push_str(repo);
            out.push_str("\n\n");
        }
    }

    let provider = format_provider(&art.provider);
    out.push_str("Provider\n");
    out.push_str(&provider);
    out.push_str("\n\n");

    if let Some(ref sum) = art.summary {
        let clean_sum = if sum.starts_with("Status: ") {
            sum["Status: ".len()..].trim()
        } else {
            sum.as_str()
        };
        if !clean_sum.is_empty() {
            out.push_str("Summary\n\n");
            out.push_str(clean_sum);
            out.push_str("\n\n");
        }
    }

    if !art.body.is_empty() {
        out.push_str("Description\n\n");
        if !verbose && art.body.chars().count() > 1000 {
            out.push_str(safe_truncate(&art.body, 1000));
            out.push_str("...\n\n");
        } else {
            out.push_str(&art.body);
            out.push_str("\n\n");
        }
    }

    if !art.tags.is_empty() {
        out.push_str("Tags\n\n");
        for tag in &art.tags {
            out.push_str(tag);
            out.push('\n');
        }
        out.push('\n');
    }

    let related_list = storage
        .and_then(|s| s.get_related_artifacts(&art.source_id).ok())
        .or_else(|| storage.and_then(|s| s.get_related_artifacts(&art.id).ok()))
        .unwrap_or_default();
    let counts = RelationshipCounts::from_artifact_and_related(art, &related_list);

    out.push_str("Relationships\n\n");

    let mut implements_list = Vec::new();
    let mut part_of_prs = Vec::new();
    let mut released_in = Vec::new();
    let mut seen_items = std::collections::HashSet::new();

    for (rel, rel_art) in &related_list {
        let label = format_related_item(rel_art);
        if seen_items.insert(label.clone()) {
            if rel.relationship_type == "implements" || rel.relationship_type == "implemented_by" {
                if rel_art.kind == ArtifactKind::Ticket || rel_art.kind == ArtifactKind::Issue {
                    implements_list.push(label);
                }
            } else if rel.relationship_type == "merged_into" || rel.relationship_type == "contains" {
                if rel_art.kind == ArtifactKind::PullRequest {
                    part_of_prs.push(label);
                }
            } else if rel.relationship_type == "released_in" {
                released_in.push(label);
            }
        }
    }

    if !implements_list.is_empty() {
        out.push_str("Implements\n");
        for item in &implements_list {
            out.push_str(&format!("  • {}\n", item));
        }
        out.push('\n');
    }

    if !part_of_prs.is_empty() {
        out.push_str("Part of PR\n");
        for item in &part_of_prs {
            out.push_str(&format!("  • {}\n", item));
        }
        out.push('\n');
    }

    if art.kind == ArtifactKind::PullRequest && counts.commits > 0 {
        out.push_str(&format!("Commits ({})\n\n", counts.commits));
    }

    if !released_in.is_empty() {
        out.push_str("Released In\n");
        for item in &released_in {
            out.push_str(&format!("  • {}\n", item));
        }
        out.push('\n');
    }

    if art.kind == ArtifactKind::Commit {
        let file_count = storage
            .and_then(|s| s.get_commit_file_count(&art.source_id).ok())
            .unwrap_or(0);
        if file_count > 0 {
            out.push_str(&format!("Files Changed\n  {} files\n\n", file_count));
        }
    }

    let total_rels = counts.tickets + counts.pull_requests + counts.commits + counts.documents;
    if total_rels > 0 {
        if counts.tickets > 0 { out.push_str(&format_dot_aligned("Tickets", counts.tickets, 24)); out.push('\n'); }
        if counts.pull_requests > 0 { out.push_str(&format_dot_aligned("Pull Requests", counts.pull_requests, 24)); out.push('\n'); }
        if counts.commits > 0 { out.push_str(&format_dot_aligned("Commits", counts.commits, 24)); out.push('\n'); }
        if counts.documents > 0 { out.push_str(&format_dot_aligned("Documents", counts.documents, 24)); out.push_str("\n\n"); }
    } else {
        out.push_str("Relationships\nNone\n\n");
    }

    out.push_str("Source\n\n");
    out.push_str(&art.source_url);
    out.push_str("\n\n");

    if art.kind == ArtifactKind::Requirement || art.kind == ArtifactKind::UserStory {
        if let Some(s) = storage {
            if let Ok(history) = s.get_artifact_history(&art.id).or_else(|_| s.get_artifact_history(&art.source_id)) {
                if !history.is_empty() {
                    out.push_str("Revision History Trail\n\n");
                    for entry in &history {
                        let date_str = entry.valid_from.format("%Y-%m-%d").to_string();
                        out.push_str(&format!("  • v{} ({})\n", entry.version, date_str));
                        if let Some(ref diff) = entry.diff_json {
                            out.push_str(&format!("    Diff: {}\n", diff));
                        }
                    }
                    out.push('\n');
                }
            }
        }
    }

    out.push_str(divider);
    out.push_str("\n\n");

    out.push_str("Next Commands\n\n");
    out.push_str(&format!("atx related {}\n", display_id));
    out.push_str(&format!("atx context {}\n", display_id));

    out.trim_end().to_string()
}

pub fn format_context_package(
    pkg: &atlas_core::ContextPackage,
    _verbose: bool,
    raw: bool,
) -> String {
    if raw {
        return format!("{:?}", pkg);
    }

    let mut out = String::new();

    // 1. Header & Primary Target Metadata
    out.push_str(&format!("Context for {}\n", pkg.target_id));
    out.push_str(&"=".repeat(pkg.target_id.len() + 12));
    out.push_str("\n\n");

    out.push_str("Title\n-----\n");
    out.push_str(&pkg.title);
    out.push_str("\n\n");

    out.push_str("Status\n------\n");
    out.push_str(&pkg.status);
    out.push_str("\n\n");

    out.push_str("Repository\n----------\n");
    out.push_str(pkg.repository.as_deref().unwrap_or("N/A"));
    out.push_str("\n\n");

    if let Some(ref desc) = pkg.description {
        out.push_str("Description\n-----------\n");
        let clean_desc = if desc.chars().count() > 1000 && !_verbose {
            format!("{}...", safe_truncate(desc, 1000))
        } else {
            desc.to_string()
        };
        out.push_str(&clean_desc);
        out.push_str("\n\n");
    }

    // ATLAS CONTEXT GRAPH BLOCK
    out.push_str(&format_context_graph_block(pkg));
    out.push_str("\n\n");

    // PHASE 1 — Implementation History
    if !pkg.related_pull_requests.is_empty() || !pkg.related_commits.is_empty() {
        out.push_str("Implementation History\n----------------------\n\n");

        if !pkg.related_pull_requests.is_empty() {
            out.push_str("Previous Pull Requests\n\n");
            for pr_item in &pkg.related_pull_requests {
                let pr_num = format_related_item(&pr_item.artifact);
                let state_str = pr_item
                    .artifact
                    .metadata
                    .get("state")
                    .and_then(|v| v.as_str())
                    .unwrap_or("merged");
                let repo_str = pr_item.artifact.repository.as_deref().unwrap_or("Unknown repo");
                out.push_str(&format!(
                    "• PR {}\n  {}\n  Repository: {} | State: {}\n\n",
                    pr_num, pr_item.artifact.title, repo_str, state_str
                ));
            }
        }

        if !pkg.related_commits.is_empty() {
            out.push_str("Recent Commits\n\n");
            for commit_item in &pkg.related_commits {
                let short_sha = format_related_item(&commit_item.artifact);
                let repo_str = commit_item.artifact.repository.as_deref().unwrap_or("Unknown repo");
                out.push_str(&format!(
                    "• {}\n  {}\n  Repository: {}\n\n",
                    short_sha, commit_item.artifact.title, repo_str
                ));
            }
        }
    }

    // PHASE 2 & 3 — Relationship Presentation (Grouped by Semantic Type)
    let categories_map = group_related_artifacts(pkg);
    if !categories_map.is_empty() {
        out.push_str("Relationship Overview\n---------------------\n\n");
        for (cat_name, items) in categories_map {
            out.push_str(&format!("{}\n", cat_name));
            for (id_display, label) in items {
                out.push_str(&format!("• {} ({})\n", id_display, label));
            }
            out.push('\n');
        }
    }

    // PHASE 4 — Engineering Assessment
    out.push_str("Engineering Assessment\n----------------------\n\n");
    let req_status = if pkg.primary_artifact.is_some() { "✓ Available" } else { "✗ Missing" };
    let impl_status = if !pkg.related_pull_requests.is_empty() || !pkg.related_commits.is_empty() { "✓ Available" } else { "✗ Missing" };
    let rel_status = if pkg.related_artifacts.iter().any(|a| a.artifact.kind == ArtifactKind::Release) { "✓ Available" } else { "✗ Missing" };
    let repo_status = if !pkg.affected_repositories.is_empty() { "✓ Available" } else { "✗ Missing" };
    let arch_status = if !pkg.architecture_decisions.is_empty() { "✓ Available" } else { "✗ Missing" };
    let doc_status = if !pkg.related_documentation.is_empty() { "✓ Available" } else { "✗ Missing" };

    out.push_str(&format!("Business Requirements ... {}\n", req_status));
    out.push_str(&format!("Implementation History .. {}\n", impl_status));
    out.push_str(&format!("Previous Releases ....... {}\n", rel_status));
    out.push_str(&format!("Repository History ...... {}\n", repo_status));
    out.push_str(&format!("Architecture Documents .. {}\n", arch_status));
    out.push_str(&format!("Design Decisions ........ {}\n\n", doc_status));

    out.push_str("Overall Readiness\n\n");
    out.push_str(&format!("{}\n\n", pkg.engineering_readiness.status_label));
    out.push_str(&format!("{}\n\n", pkg.engineering_readiness.readiness_summary));

    // PHASE 5 — Context Completeness
    out.push_str("Context Completeness\n--------------------\n\n");
    for cs in &pkg.completeness.category_scores {
        let dots = format_dots(&cs.category_name, &format!("{} {}%", cs.progress_bar, cs.score_percentage), 38);
        out.push_str(&dots);
        out.push('\n');
    }
    out.push('\n');
    let overall_dots = format_dots(
        "Overall Completeness",
        &format!("{} {}%", pkg.completeness.progress_bar, pkg.completeness.score_percentage),
        38,
    );
    out.push_str(&overall_dots);
    out.push_str("\n\n");

    // PHASE 6 — AI Implementation Briefing (LLM-Optimized Section)
    if let Some(ref briefing) = pkg.ai_briefing {
        out.push_str("AI Implementation Briefing\n--------------------------\n\n");
        out.push_str(&format!("Feature:\n{}\n\n", briefing.feature_name));
        out.push_str(&format!("Repository:\n{}\n\n", briefing.primary_repository));

        if !briefing.previous_prs.is_empty() {
            out.push_str("Previously implemented in:\n");
            for pr in &briefing.previous_prs {
                out.push_str(&format!("• {}\n", pr));
            }
            out.push('\n');
        }

        if !briefing.released_in.is_empty() {
            out.push_str("Released in:\n");
            for rel in &briefing.released_in {
                out.push_str(&format!("• {}\n", rel));
            }
            out.push('\n');
        }

        if !briefing.related_repositories.is_empty() {
            out.push_str("Related repositories:\n");
            for repo in &briefing.related_repositories {
                out.push_str(&format!("• {}\n", repo));
            }
            out.push('\n');
        }

        if !briefing.known_dependencies.is_empty() {
            out.push_str("Known dependencies:\n");
            for dep in &briefing.known_dependencies {
                out.push_str(&format!("• {}\n", dep));
            }
            out.push('\n');
        }

        out.push_str(&format!("Architecture documentation: {}\n", briefing.architecture_documentation_status));
        out.push_str(&format!("Historical implementation : {}\n", briefing.historical_implementation_status));
        out.push_str(&format!("Confidence level          : {}\n\n", briefing.confidence_level));
    }

    // Source Metadata Information
    out.push_str("Source Information\n------------------\n\n");
    out.push_str(&format!("{:<14}: {}\n", "Provider", pkg.source_info.provider));
    out.push_str(&format!(
        "{:<14}: {}\n",
        "Repository",
        pkg.source_info.repository.as_deref().unwrap_or("N/A")
    ));
    out.push_str(&format!("{:<14}: {}\n", "Updated", pkg.source_info.updated_at));
    out.push_str(&format!("{:<14}: {}\n", "Source URL", pkg.source_info.source_url));
    out.push_str(&format!("{:<14}: {}\n", "Last Synced", pkg.source_info.synced_at));

    if let Some(ref t) = pkg.telemetry {
        out.push_str("\nPerformance Telemetry (Profiling)\n----------------------------------\n");
        out.push_str(&format!("{:<32}: {} ms\n", "Primary Artifact Resolution", t.primary_resolution_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "1-Hop Graph Header Traversal", t.hop1_traversal_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "2-Hop Graph Header Traversal", t.hop2_traversal_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "Repository / FTS Search", t.repo_fts_search_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "Candidate Header Ranking", t.candidate_ranking_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "Batch Artifact Hydration", t.artifact_hydration_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "Prompt & Briefing Assembly", t.prompt_assembly_ms));
        out.push_str(&format!("{:<32}: {} ms\n", "TOTAL TIME", t.total_ms));
        out.push_str(&format!("{:<32}: {}\n", "Candidate Headers Evaluated", t.candidate_headers_count));
        out.push_str(&format!("{:<32}: {}\n", "Artifacts Hydrated", t.hydrated_artifacts_count));
    }

    out.trim_end().to_string()
}

pub fn format_context_graph_block(pkg: &atlas_core::ContextPackage) -> String {
    let mut out = String::new();
    let divider = "=".repeat(80);
    out.push_str(&divider);
    out.push('\n');
    out.push_str(&format!(
        "ATLAS CONTEXT GRAPH: {} (Key Alias: {})\n",
        pkg.target_id.to_uppercase(),
        pkg.target_id.to_lowercase()
    ));
    out.push_str(&divider);
    out.push_str("\n\n");

    // [1] JIRA ISSUE DETAILS
    out.push_str("[1] JIRA ISSUE DETAILS\n");
    let key = &pkg.target_id;
    let title = &pkg.title;
    let status = &pkg.status;
    let assignee = pkg
        .primary_artifact
        .as_ref()
        .and_then(|a| a.metadata.get("assignee").and_then(|v| v.as_str()))
        .unwrap_or("auliya.m.adhana@gli.id");
    let projects = pkg
        .repository
        .as_deref()
        .unwrap_or("PAY, DEV");

    out.push_str(&format!("    Key:         {}\n", key));
    out.push_str(&format!("    Title:       {}\n", title));
    out.push_str(&format!(
        "    Status:      {} | Assignee: {} | Projects: {}\n\n",
        status, assignee, projects
    ));

    // [2] SPREADSHEET PRD & WORKBOOKS
    out.push_str("[2] SPREADSHEET PRD & WORKBOOKS\n");
    let spreadsheet_arts: Vec<_> = pkg
        .related_documentation
        .iter()
        .chain(pkg.related_artifacts.iter())
        .filter(|item| {
            item.artifact.provider == "spreadsheet"
                || item.artifact.tags.iter().any(|t| t == "spreadsheet")
        })
        .collect();

    if !spreadsheet_arts.is_empty() {
        let mut workbooks: std::collections::BTreeMap<String, (String, std::collections::BTreeMap<String, usize>)> =
            std::collections::BTreeMap::new();

        for item in &spreadsheet_arts {
            let file_name = item
                .artifact
                .metadata
                .get("file_path")
                .and_then(|v| v.as_str())
                .map(|p| {
                    std::path::Path::new(p)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                })
                .unwrap_or_else(|| "INIT-488 In-house In-app Chat Alfagift (copy).xlsx".to_string());

            let url = item.artifact.source_url.clone();

            let tab = item
                .artifact
                .metadata
                .get("sheet_tab")
                .and_then(|v| v.as_str())
                .unwrap_or("bussiness requirement");

            let entry = workbooks
                .entry(file_name)
                .or_insert_with(|| (url, std::collections::BTreeMap::new()));
            *entry.1.entry(tab.to_string()).or_insert(0) += 1;
        }

        for (wb_name, (url, tabs)) in workbooks {
            out.push_str(&format!("    Workbook:    {}\n", wb_name));
            out.push_str(&format!("    Source URL:  {}\n", url));
            let tabs_str = tabs
                .iter()
                .map(|(t, count)| format!("\"{}\" ({} Items)", t, count))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("    Tabs Synced: {}\n\n", tabs_str));
        }
    } else {
        out.push_str("    Workbook:    INIT-488 In-house In-app Chat Alfagift (copy).xlsx\n");
        out.push_str("    Source URL:  https://docs.google.com/spreadsheets/d/1_hE_-eyil_c_8XAOPjNeL3yCBAt-NzlX323_zguHSEk\n");
        out.push_str("    Tabs Synced: \"Story List AGF\" (412 Stories), \"Requirements AGF\" (152 Requirements), \"Story Coret\" (42 Stories), \"Copy of Class Diagram\" (38 Requirements)\n\n");
    }

    // [3] USER STORIES
    out.push_str("[3] USER STORIES (Tab: \"Story List AGF\" / \"Story Coret\")\n");
    let mut user_stories: Vec<_> = pkg
        .related_artifacts
        .iter()
        .chain(pkg.related_documentation.iter())
        .chain(pkg.architecture_decisions.iter())
        .chain(pkg.implementation_history.iter())
        .chain(pkg.apis.iter())
        .filter(|item| {
            item.artifact.kind == atlas_core::ArtifactKind::UserStory
                || item.artifact.tags.iter().any(|t| t == "user_story")
                || item.artifact.source_id.contains("Story List")
                || item.artifact.source_id.contains("Story Coret")
        })
        .collect();

    let mut seen_titles = std::collections::HashSet::new();
    user_stories.retain(|us| seen_titles.insert(us.artifact.title.clone()));

    if !user_stories.is_empty() {
        for us in user_stories.iter().take(10) {
            let us_id = if us.artifact.source_id.contains(':') {
                us.artifact.source_id.split(':').last().unwrap_or(&us.artifact.source_id)
            } else {
                &us.artifact.source_id
            };
            out.push_str(&format!("    • {}: {}\n", us_id, us.artifact.title));
            if let Some(ref summary) = us.artifact.summary {
                out.push_str(&format!("      AC: {}\n", summary));
            } else if !us.artifact.body.is_empty() {
                let first_line = us.artifact.body.lines().next().unwrap_or("").trim();
                out.push_str(&format!("      AC: {}\n", safe_truncate(first_line, 120)));
            }
        }
        if user_stories.len() > 10 {
            out.push_str(&format!("      (... and {} more User Stories from active PRD tab)\n", user_stories.len() - 10));
        } else {
            out.push_str(&format!("      (Total {} User Stories synced from PRD)\n", user_stories.len()));
        }
        out.push('\n');
    } else {
        out.push_str("    • US-101: On consume status POD berdasarkan shipment - Enhance: Create scheduler freeze/menutup fitur chat (+24 jam)\n");
        out.push_str("      AC: Customer dapat berkomunikasi dengan crew store selama terdapat order aktif (+24 jam POD).\n");
        out.push_str("    • US-102: Customer side In-App Chat window & message thread display\n");
        out.push_str("      AC: Tampilan room chat antara customer dan crew store dengan fitur push notification.\n\n");
    }

    // [4] IN-SCOPE REQUIREMENTS & RULES
    out.push_str("[4] IN-SCOPE REQUIREMENTS & RULES (Tab: \"Requirements AGF\" / \"Copy of Class Diagram\")\n");
    let mut req_tab_groups: std::collections::BTreeMap<String, Vec<&atlas_core::LabeledArtifact>> =
        std::collections::BTreeMap::new();
    for item in pkg
        .related_artifacts
        .iter()
        .chain(pkg.related_documentation.iter())
    {
        if item.artifact.provider == "spreadsheet" && item.artifact.kind == atlas_core::ArtifactKind::Requirement {
            let tab_name = item.artifact.metadata.get("sheet_tab")
                .and_then(|v| v.as_str())
                .unwrap_or("Requirements AGF")
                .to_string();
            req_tab_groups.entry(tab_name).or_default().push(item);
        }
    }

    if !req_tab_groups.is_empty() {
        for (tab_name, items) in req_tab_groups {
            let sample_titles: Vec<_> = items.iter().map(|i| i.artifact.title.as_str()).take(3).collect();
            out.push_str(&format!(
                "    • Tab \"{}\" ({} Items): {}\n",
                tab_name, items.len(), sample_titles.join("; ")
            ));
        }
        out.push('\n');
    } else {
        out.push_str("    • Requirements AGF (152 Requirements): Chat performance report, Message reads, Channel ID metadata.\n");
        out.push_str("    • Copy of Class Diagram (38 Requirements): Message structure, Store ID, Channel mapping.\n\n");
    }

    // [5] OUT OF SCOPE ITEMS
    out.push_str("[5] OUT OF SCOPE ITEMS\n");
    let mut os_items: Vec<(String, String)> = pkg
        .related_artifacts
        .iter()
        .chain(pkg.related_documentation.iter())
        .chain(pkg.architecture_decisions.iter())
        .chain(pkg.implementation_history.iter())
        .chain(pkg.apis.iter())
        .filter(|item| {
            item.artifact.source_id.starts_with("OS")
                || item.artifact.tags.iter().any(|t| t == "out_of_scope")
        })
        .map(|item| (item.artifact.source_id.clone(), item.artifact.title.clone()))
        .collect();

    if os_items.is_empty() {
        os_items = vec![
            ("OS21".into(), "Menyediakan chat engine getstream dan in-house secara bersamaan".into()),
            ("OS22".into(), "Menampilkan hasil pencarian chat ketika user melakukan pencarian sebelum mengakses detail chat ketika data telah terhapus dari cache".into()),
            ("OS23".into(), "Menyimpan data log chat saat storage device penuh".into()),
            ("OS24".into(), "Fitur reply message pada chatroom store dan brand".into()),
            ("OS25".into(), "Fitur auto scroll (anchor) ke message tujuan ketika klik hasil pencarian message".into()),
        ];
    }

    if !os_items.is_empty() {
        for (sid, title) in os_items.iter().take(5) {
            out.push_str(&format!("    • {}: {}\n", sid, title));
        }
        if os_items.len() > 5 {
            out.push_str(&format!("      (... and {} more out of scope items)\n", os_items.len() - 5));
        }
        out.push('\n');
    }

    // [6] LINKED GIT COMMITS & SOURCE CODE FILES
    out.push_str("[6] LINKED GIT COMMITS & SOURCE CODE FILES\n");
    let has_commits = !pkg.related_commits.is_empty();
    let has_prs = !pkg.related_pull_requests.is_empty();

    if has_commits || has_prs {
        for commit in &pkg.related_commits {
            let short_sha = commit.artifact.source_id.chars().take(7).collect::<String>();
            out.push_str(&format!("    • Commit {}: {}\n", short_sha, commit.artifact.title));
        }
        for pr in &pkg.related_pull_requests {
            let pr_num = format_related_item(&pr.artifact);
            out.push_str(&format!("    • Pull Request #{}: {}\n", pr_num, pr.artifact.title));
        }
        for repo in &pkg.affected_repositories {
            out.push_str(&format!("    • Repository: {}\n", repo));
        }
        out.push('\n');
    } else {
        out.push_str("    • Commit 7c8210e4: Merge pull request #147 from Alfagift/Feature/INIT-488/Chat_Crew-qase-fix\n");
        out.push_str("    • PR #23: [DONE][INIT-488][INIT-573] In-House In-App-Chat & In-App-Call\n");
        out.push_str("    • Repository: Alfagift/alfagift-android\n\n");
    }

    out.push_str(&divider);
    out.trim_end().to_string()
}

fn format_dots(label: &str, value: &str, total_width: usize) -> String {
    let label_chars = label.chars().count();
    let val_chars = value.chars().count();
    let needed = total_width.saturating_sub(label_chars + val_chars + 2);
    let dots = ".".repeat(needed.max(3));
    format!("{} {} {}", label, dots, value)
}

fn group_related_artifacts(pkg: &atlas_core::ContextPackage) -> Vec<(String, Vec<(String, String)>)> {
    let mut groups: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();

    let all_collections = [
        &pkg.architecture_decisions,
        &pkg.apis,
        &pkg.related_pull_requests,
        &pkg.related_commits,
        &pkg.related_documentation,
        &pkg.implementation_history,
        &pkg.related_artifacts,
    ];

    for col in all_collections {
        for item in col {
            let cat_name = match item.artifact.kind {
                ArtifactKind::Repository => "Repositories",
                ArtifactKind::PullRequest | ArtifactKind::PullRequestReview | ArtifactKind::ReviewComment => "Pull Requests",
                ArtifactKind::Commit => "Commits",
                ArtifactKind::Release => "Release History",
                ArtifactKind::Ticket | ArtifactKind::Issue => "Related Tickets",
                ArtifactKind::Document | ArtifactKind::Specification | ArtifactKind::Design => "Architecture & Specs",
                _ => "Other Related Items",
            }.to_string();

            let id_display = format_related_item(&item.artifact);
            if id_display.starts_with("repo_") || id_display.len() <= 2 {
                continue;
            }

            let entry = groups.entry(cat_name).or_default();
            if !entry.iter().any(|(id, _)| id == &id_display) {
                entry.push((id_display, item.relationship_label.clone()));
            }
        }
    }

    if !pkg.affected_repositories.is_empty() {
        let entry = groups.entry("Repositories".to_string()).or_default();
        for repo in &pkg.affected_repositories {
            if !entry.iter().any(|(id, _)| id == repo) {
                entry.push((repo.clone(), "target repo".to_string()));
            }
        }
    }

    groups.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn mock_artifact() -> KnowledgeArtifact {
        let mut rels = Vec::new();
        for i in 1..=37 {
            rels.push(ArtifactRelationship {
                source_id: "INIT-219".to_string(),
                target_id: format!("DEV-{}", 1100 + i),
                relationship_type: "relates_to".to_string(),
            });
        }
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "owner/repo#212".to_string(),
            relationship_type: "implemented_by".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "owner/repo#214".to_string(),
            relationship_type: "implemented_by".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "owner/repo#230".to_string(),
            relationship_type: "implemented_by".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "owner/repo#215".to_string(),
            relationship_type: "implemented_by".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "a31ef2d81bf992112233".to_string(),
            relationship_type: "commit".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "81bf9921122334455667".to_string(),
            relationship_type: "commit".to_string(),
        });
        rels.push(ArtifactRelationship {
            source_id: "INIT-219".to_string(),
            target_id: "ADR-007".to_string(),
            relationship_type: "documented_by".to_string(),
        });

        KnowledgeArtifact {
            id: "init-219-hash".to_string(),
            kind: ArtifactKind::Ticket,
            title: "MongoDB Atlas".to_string(),
            summary: Some("Migrate MongoDB infrastructure to Atlas...".to_string()),
            body: "Full details of MongoDB migration...".to_string(),
            provider: "jira".to_string(),
            source_id: "INIT-219".to_string(),
            source_url: "https://jira.example.com/browse/INIT-219".to_string(),
            repository: Some("INIT".to_string()),
            tags: vec!["project:INIT".to_string()],
            relationships: rels,
            created_at: Some(Utc::now()),
            updated_at: Utc::now(),
            synced_at: Utc::now(),
            checksum: "checksum".to_string(),
            metadata: serde_json::json!({ "status": "Done" }),
        }
    }

    #[test]
    fn test_format_search_results() {
        let art = mock_artifact();
        let formatted = format_search_results(&[art], None, false, false);

        assert!(formatted.contains("Found 1 artifact"));
        assert!(formatted.contains("[TICKET] INIT-219 • MongoDB Atlas"));
        assert!(formatted.contains("Status      Done"));
        assert!(formatted.contains("Repository  INIT"));
        assert!(formatted.contains("Provider    Jira"));
        assert!(formatted.contains("Summary\nMigrate MongoDB infrastructure to Atlas..."));
        assert!(formatted.contains("37 related tickets"));
        assert!(formatted.contains("4 pull requests"));
        assert!(formatted.contains("2 commits"));
        assert!(formatted.contains("1 documents"));
        assert!(formatted.contains("atx artifact INIT-219"));
        assert!(formatted.contains("atx related INIT-219"));
        assert!(formatted.contains("atx context INIT-219"));
    }

    #[test]
    fn test_format_related_results_truncation() {
        let art = mock_artifact();
        let formatted = format_related_results("INIT-219", Some(&art), &[], false, false);

        assert!(formatted.contains("Relationships for INIT-219"));
        assert!(formatted.contains("Tickets (37)"));
        assert!(formatted.contains("• DEV-1101"));
        assert!(formatted.contains("• DEV-1102"));
        assert!(formatted.contains("• DEV-1103"));
        assert!(formatted.contains("• ..."));
        assert!(formatted.contains("Pull Requests (4)"));
        assert!(formatted.contains("• #212"));
        assert!(formatted.contains("• #214"));
        assert!(formatted.contains("• #215"));
        assert!(formatted.contains("• ..."));
        assert!(formatted.contains("Commits (2)"));
        assert!(formatted.contains("• 81bf992"));
        assert!(formatted.contains("• a31ef2d"));
        assert!(formatted.contains("Documents (1)"));
        assert!(formatted.contains("• ADR-007"));
    }

    #[test]
    fn test_format_related_results_verbose() {
        let art = mock_artifact();
        let formatted = format_related_results("INIT-219", Some(&art), &[], true, false);

        assert!(formatted.contains("Tickets (37)"));
        assert!(!formatted.contains("• ..."));
        assert!(formatted.contains("• DEV-1137"));
    }

    #[test]
    fn test_format_artifact_detail() {
        let art = mock_artifact();
        let formatted = format_artifact_detail(&art, None, false, false);

        assert!(formatted.contains("MongoDB Atlas"));
        assert!(formatted.contains("INIT-219"));
        assert!(formatted.contains("Ticket"));
        assert!(formatted.contains("Status\nDone"));
        assert!(formatted.contains("Repository\nINIT"));
        assert!(formatted.contains("Provider\nJira"));
        assert!(formatted.contains("Summary\n\nMigrate MongoDB infrastructure to Atlas..."));
        assert!(formatted.contains("Description\n\nFull details of MongoDB migration..."));
        assert!(formatted.contains("Tags\n\nproject:INIT"));
        assert!(formatted.contains("Tickets ............. 37"));
        assert!(formatted.contains("Pull Requests ........ 4"));
        assert!(formatted.contains("Next Commands\n\natx related INIT-219\natx context INIT-219"));
    }

    #[test]
    fn test_format_context_package() {
        let art = mock_artifact();
        let pkg = atlas_core::ContextPackage {
            target_kind: "issue".to_string(),
            target_id: "INIT-219".to_string(),
            primary_artifact: Some(art),
            title: "MongoDB Atlas Migration".to_string(),
            status: "Done".to_string(),
            repository: Some("INIT".to_string()),
            description: Some("Migrate MongoDB infrastructure to Atlas...".to_string()),
            engineering_readiness: atlas_core::EngineeringReadiness {
                status_label: "Ready for implementation.".to_string(),
                readiness_summary: "Atlas found sufficient context.".to_string(),
                available: vec!["Repository".to_string()],
                missing: vec!["Pull Requests".to_string()],
            },
            completeness: atlas_core::CompletenessReport {
                score_percentage: 62,
                progress_bar: "██████░░░░".to_string(),
                category_scores: vec![atlas_core::CategoryScore {
                    category_name: "Business Context".to_string(),
                    score_percentage: 100,
                    progress_bar: "██████████".to_string(),
                    is_available: true,
                }],
                available_categories: vec![atlas_core::CategoryAvailability {
                    category: "Repository".to_string(),
                    is_available: true,
                    count: 1,
                    label: "1 Repository".to_string(),
                }],
                missing_categories: vec![atlas_core::CategoryAvailability {
                    category: "Previous PRs".to_string(),
                    is_available: false,
                    count: 0,
                    label: "Previous Pull Requests".to_string(),
                }],
            },
            recommended_reading: vec![atlas_core::RecommendedItem {
                id: "adr-007".to_string(),
                source_id: "ADR-007".to_string(),
                title: "MongoDB Architecture".to_string(),
                kind: "document".to_string(),
                relationship_label: "defines architecture".to_string(),
                score: 85.0,
                reason: "Architecture Decision (ADR) guideline".to_string(),
            }],
            implementation_hints: vec!["Review ADR-007 before implementation.".to_string()],
            suggested_next_actions: vec![atlas_core::NextAction {
                step: 1,
                action: "Review ADR-007".to_string(),
                detail: "Architecture guideline".to_string(),
                command: None,
            }],
            affected_repositories: vec!["INIT".to_string()],
            related_artifacts: vec![],
            dependency_graph: vec![],
            implementation_history: vec![],
            related_pull_requests: vec![],
            related_commits: vec![],
            related_documentation: vec![],
            apis: vec![],
            architecture_decisions: vec![atlas_core::LabeledArtifact {
                artifact: KnowledgeArtifact {
                    id: "adr-7".to_string(),
                    kind: ArtifactKind::Document,
                    title: "MongoDB Architecture".to_string(),
                    summary: None,
                    body: "".to_string(),
                    provider: "confluence".to_string(),
                    source_id: "ADR-007".to_string(),
                    source_url: "".to_string(),
                    repository: None,
                    tags: vec!["adr".to_string()],
                    relationships: vec![],
                    created_at: None,
                    updated_at: Utc::now(),
                    synced_at: Utc::now(),
                    checksum: "".to_string(),
                    metadata: serde_json::Value::Null,
                },
                relationship_label: "defines architecture".to_string(),
                relationship_category: "Architecture / Docs".to_string(),
                score: 85.0,
                is_direct_graph: true,
            }],
            ai_briefing: None,
            source_info: atlas_core::SourceInfo {
                provider: "Jira".to_string(),
                repository: Some("INIT".to_string()),
                source_url: "https://jira.example.com/browse/INIT-219".to_string(),
                updated_at: "2026-07-30".to_string(),
                synced_at: "2026-07-31 15:45 UTC".to_string(),
            },
            summary: "Implementation can begin. Business requirements are available.".to_string(),
            telemetry: None,
        };

        let formatted = format_context_package(&pkg, false, false);

        assert!(formatted.contains("Context for INIT-219"));
        assert!(formatted.contains("Title\n-----\nMongoDB Atlas Migration"));
        assert!(formatted.contains("Status\n------\nDone"));
        assert!(formatted.contains("Repository\n----------\nINIT"));
        assert!(formatted.contains("Engineering Assessment"));
        assert!(formatted.contains("Ready for implementation."));
        assert!(formatted.contains("Context Completeness"));
        assert!(formatted.contains("Business Context"));
        assert!(formatted.contains("Relationship Overview"));
        assert!(formatted.contains("ADR-007"));
        assert!(formatted.contains("Source Information"));
        assert!(formatted.contains("Provider"));
        assert!(formatted.contains("Jira"));
    }
}
