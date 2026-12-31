//! Deterministic offline search over a guide manifest using the person's own words.
//!
//! No model, no network, and no persistence of queries.

use std::collections::BTreeSet;

use super::manifest::GuideManifest;

/// Kind of entity returned by [`search_manifest`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SearchResultKind {
    Topic,
    Tour,
    Checklist,
    PanelTask,
}

/// A single ranked offline search result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub kind: SearchResultKind,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub score: u32,
    pub tour_id: Option<String>,
    pub anchor_id: Option<String>,
    pub action_id: Option<String>,
    pub panel_id: Option<String>,
}

/// Grouped and ranked search output from [`search_manifest`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    pub topic_ids: Vec<String>,
    pub tour_ids: Vec<String>,
    pub checklist_ids: Vec<String>,
    pub panel_task_hits: Vec<SearchHit>,
}

/// Searches `manifest` deterministically across `terms`, titles, questions,
/// answers, descriptions, summaries, and panel/task labels.
///
/// Matches in `terms` rank highest. Role-matched items receive a modest boost
/// without hiding useful global answers.
pub fn search_manifest(
    manifest: &GuideManifest,
    query: &str,
    locale: &str,
    active_role_id: Option<&str>,
) -> SearchResults {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return SearchResults::default();
    }

    let query_lower = trimmed.to_lowercase();
    let tokens = tokenize(&query_lower);
    if tokens.is_empty() {
        return SearchResults::default();
    }

    let mut hits = Vec::new();

    for topic in &manifest.topics {
        let question = topic.question.resolve(locale);
        let answer = topic.answer.resolve(locale);
        let mut score = score_entry(
            &query_lower,
            &tokens,
            &topic.terms,
            &[question],
            &[answer],
        );
        if score > 0 {
            score += role_boost(&topic.role_ids, active_role_id);
            hits.push(SearchHit {
                kind: SearchResultKind::Topic,
                id: topic.id.clone(),
                title: question.to_owned(),
                snippet: answer.to_owned(),
                score,
                tour_id: topic.tour_id.clone(),
                anchor_id: topic.anchor_id.clone(),
                action_id: topic.action_id.clone(),
                panel_id: topic.panel_ids.first().cloned(),
            });
        }
    }

    for tour in &manifest.tours {
        let title = tour.title.resolve(locale);
        let desc = tour.description.resolve(locale);
        let mut step_terms: Vec<String> = Vec::new();
        let mut step_texts: Vec<&str> = vec![desc];
        for step in &tour.steps {
            step_terms.extend(step.terms.iter().cloned());
            step_texts.push(step.title.resolve(locale));
            step_texts.push(step.body.resolve(locale));
        }
        let mut score = score_entry(&query_lower, &tokens, &step_terms, &[title], &step_texts);
        if score > 0 {
            score += role_boost(&tour.role_ids, active_role_id);
            hits.push(SearchHit {
                kind: SearchResultKind::Tour,
                id: tour.id.clone(),
                title: title.to_owned(),
                snippet: desc.to_owned(),
                score,
                tour_id: Some(tour.id.clone()),
                anchor_id: tour.steps.first().and_then(|s| s.anchor_id.clone()),
                action_id: None,
                panel_id: tour.steps.first().and_then(|s| s.panel_id.clone()),
            });
        }
    }

    for item in &manifest.checklist {
        let title = item.title.resolve(locale);
        let summary = item.summary.resolve(locale);
        let mut score = score_entry(&query_lower, &tokens, &[], &[title], &[summary]);
        if score > 0 {
            score += role_boost(&item.role_ids, active_role_id);
            hits.push(SearchHit {
                kind: SearchResultKind::Checklist,
                id: item.id.clone(),
                title: title.to_owned(),
                snippet: summary.to_owned(),
                score,
                tour_id: item.tour_id.clone(),
                anchor_id: None,
                action_id: item.action_id.clone(),
                panel_id: item.panel_id.clone(),
            });
        }
    }

    for panel in &manifest.panels {
        let panel_title = panel.title.resolve(locale);
        let panel_purpose = panel.purpose.resolve(locale);
        for (idx, task) in panel.common_tasks.iter().enumerate() {
            let label = task.label.resolve(locale);
            let score = score_entry(
                &query_lower,
                &tokens,
                &task.terms,
                &[label],
                &[panel_title, panel_purpose],
            );
            if score > 0 {
                hits.push(SearchHit {
                    kind: SearchResultKind::PanelTask,
                    id: format!("{}:{idx}", panel.id),
                    title: label.to_owned(),
                    snippet: format!("{panel_title}: {panel_purpose}"),
                    score,
                    tour_id: task.tour_id.clone(),
                    anchor_id: task.anchor_id.clone(),
                    action_id: task.action_id.clone(),
                    panel_id: Some(panel.id.clone()),
                });
            }
        }
    }

    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut topic_ids = Vec::new();
    let mut tour_ids = Vec::new();
    let mut checklist_ids = Vec::new();
    let mut panel_task_hits = Vec::new();

    for hit in &hits {
        match hit.kind {
            SearchResultKind::Topic => topic_ids.push(hit.id.clone()),
            SearchResultKind::Tour => tour_ids.push(hit.id.clone()),
            SearchResultKind::Checklist => checklist_ids.push(hit.id.clone()),
            SearchResultKind::PanelTask => panel_task_hits.push(hit.clone()),
        }
    }

    SearchResults {
        hits,
        topic_ids,
        tour_ids,
        checklist_ids,
        panel_task_hits,
    }
}

/// Returns `true` if an item with `role_ids` is visible for the active role selection.
pub fn matches_role(
    role_ids: &[String],
    active_role_id: Option<&str>,
    show_everything: bool,
) -> bool {
    if show_everything || role_ids.is_empty() {
        return true;
    }
    match active_role_id {
        Some(role) if !role.is_empty() => role_ids.iter().any(|r| r == role),
        _ => true,
    }
}

fn role_boost(role_ids: &[String], active_role_id: Option<&str>) -> u32 {
    if let Some(role) = active_role_id
        && !role.is_empty()
        && role_ids.iter().any(|r| r == role)
    {
        10
    } else {
        0
    }
}

fn tokenize(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut tokens = Vec::new();
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        let lower = raw.to_lowercase();
        if !lower.is_empty() && seen.insert(lower.clone()) {
            tokens.push(lower);
        }
    }
    tokens
}

fn score_entry(
    query_lower: &str,
    tokens: &[String],
    terms: &[String],
    titles: &[&str],
    bodies: &[&str],
) -> u32 {
    let lower_terms: Vec<String> = terms.iter().map(|t| t.trim().to_lowercase()).collect();
    let lower_titles: Vec<String> = titles.iter().map(|t| t.to_lowercase()).collect();
    let lower_bodies: Vec<String> = bodies.iter().map(|b| b.to_lowercase()).collect();

    let mut score = 0u32;

    // Exact phrase match bonuses.
    if lower_terms.iter().any(|t| t == query_lower) {
        score += 120;
    } else if lower_terms.iter().any(|t| t.contains(query_lower)) {
        score += 80;
    }

    if lower_titles.iter().any(|t| t.contains(query_lower)) {
        score += 45;
    }
    if lower_bodies.iter().any(|b| b.contains(query_lower)) {
        score += 15;
    }

    let term_tokens: Vec<String> = lower_terms
        .iter()
        .flat_map(|t| tokenize(t))
        .collect();
    let title_tokens: Vec<String> = lower_titles
        .iter()
        .flat_map(|t| tokenize(t))
        .collect();
    let body_tokens: Vec<String> = lower_bodies
        .iter()
        .flat_map(|b| tokenize(b))
        .collect();

    let mut matched_tokens = 0usize;
    for q in tokens {
        let mut token_score = 0u32;

        if term_tokens.iter().any(|t| t == q) {
            token_score += 60;
        } else if term_tokens.iter().any(|t| t.starts_with(q)) {
            token_score += 30;
        }

        if title_tokens.iter().any(|t| t == q) {
            token_score += 25;
        } else if title_tokens.iter().any(|t| t.starts_with(q)) {
            token_score += 12;
        }

        if body_tokens.iter().any(|b| b == q) {
            token_score += 8;
        } else if body_tokens.iter().any(|b| b.starts_with(q)) {
            token_score += 4;
        }

        if token_score > 0 {
            matched_tokens += 1;
            score += token_score;
        }
    }

    if tokens.len() > 1 && matched_tokens == tokens.len() {
        score += 50;
    }

    score
}
