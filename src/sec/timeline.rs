use anyhow::Result;
use chrono::NaiveDate;
use serde::Serialize;

use crate::sec::{client::SecClient, models::FilingQuery};

#[derive(Debug, Clone)]
pub struct TimelineQuery {
    pub cik: u64,
    pub forms: Vec<String>,
    pub since: Option<NaiveDate>,
    pub limit: usize,
    pub include_amends: bool,
}

#[derive(Debug, Serialize)]
pub struct TimelineReport {
    pub cik: u64,
    pub company: Option<String>,
    pub since: Option<String>,
    pub event_count: usize,
    pub events: Vec<TimelineEvent>,
}

#[derive(Debug, Serialize, Clone)]
pub struct TimelineEvent {
    pub date: String,
    pub category: String,
    pub form: String,
    pub accession: String,
    pub report_date: Option<String>,
    pub summary: String,
    pub source_url: String,
}

pub const DEFAULT_TIMELINE_FORMS: &[&str] = &[
    "10-K",
    "10-Q",
    "8-K",
    "4",
    "SC 13D",
    "SC 13G",
    "SCHEDULE 13D",
    "SCHEDULE 13G",
];

impl SecClient {
    pub async fn company_timeline(&self, query: TimelineQuery) -> Result<TimelineReport> {
        let filings = self
            .filings(FilingQuery {
                cik: query.cik,
                form: None,
                latest: 250,
                from: query.since,
                to: None,
                include_amends: query.include_amends,
            })
            .await?;

        let allowed_forms: Vec<String> = if query.forms.is_empty() {
            DEFAULT_TIMELINE_FORMS
                .iter()
                .map(|f| (*f).to_ascii_uppercase())
                .collect()
        } else {
            query
                .forms
                .iter()
                .map(|f| f.trim().to_ascii_uppercase())
                .filter(|f| !f.is_empty())
                .collect()
        };

        let company = filings.first().map(|f| f.company.clone());
        let mut events: Vec<TimelineEvent> = filings
            .into_iter()
            .filter(|f| {
                let form_up = f.form.to_ascii_uppercase();
                allowed_forms.iter().any(|allowed| {
                    form_up == *allowed
                        || (query.include_amends && form_up == format!("{allowed}/A"))
                })
            })
            .map(|f| TimelineEvent {
                date: f.filing_date.clone(),
                category: classify_event(&f.form).to_string(),
                form: f.form.clone(),
                accession: f.accession.clone(),
                report_date: f.report_date.clone(),
                summary: build_summary(
                    &f.form,
                    f.primary_doc_description.as_deref(),
                    f.report_date.as_deref(),
                ),
                source_url: f.source_url.clone(),
            })
            .collect();

        events.sort_by(|a, b| {
            b.date
                .cmp(&a.date)
                .then_with(|| b.accession.cmp(&a.accession))
        });
        events.truncate(query.limit.max(1));

        Ok(TimelineReport {
            cik: query.cik,
            company,
            since: query.since.map(|d| d.to_string()),
            event_count: events.len(),
            events,
        })
    }
}

pub fn classify_event(form: &str) -> &'static str {
    let f = form.trim().to_ascii_uppercase();
    if f.starts_with("10-K") {
        "annual_report"
    } else if f.starts_with("10-Q") {
        "quarterly_report"
    } else if f.starts_with("8-K") {
        "current_event"
    } else if f == "3" || f == "4" || f == "5" || f == "4/A" {
        "insider_filing"
    } else if f.contains("13D") || f.contains("13G") {
        "ownership"
    } else if f.contains("13F") {
        "institutional"
    } else {
        "disclosure"
    }
}

fn build_summary(form: &str, desc: Option<&str>, report_date: Option<&str>) -> String {
    if let Some(d) = desc.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(rd) = report_date {
            return format!("{d} (period {rd})");
        }
        return d.to_string();
    }
    match report_date {
        Some(rd) => format!("{form} filing (period {rd})"),
        None => format!("{form} filing"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_sec_event_forms() {
        assert_eq!(classify_event("10-K"), "annual_report");
        assert_eq!(classify_event("10-Q/A"), "quarterly_report");
        assert_eq!(classify_event("8-K"), "current_event");
        assert_eq!(classify_event("4"), "insider_filing");
        assert_eq!(classify_event("SC 13D"), "ownership");
    }
}
