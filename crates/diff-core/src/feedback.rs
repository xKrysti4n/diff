use diff_types::{FeedbackCategory, FeedbackSubmission, StateSnapshot, UserConfig};

const DEFAULT_FEEDBACK_ENDPOINT: &str = "https://getdiff.pages.dev/get";

/// Submits user feedback to either a user-configured Discord webhook or the default
/// feedback service endpoint, reusing the caller's HTTP client.
pub async fn submit_feedback(
    client: &reqwest::Client,
    cfg: &UserConfig,
    snap: &StateSnapshot,
    app_version: &str,
    runtime_label: &str,
    submission: FeedbackSubmission,
) -> Result<(), String> {
    let message = submission.message.trim();
    if message.is_empty() {
        return Err("Feedback message cannot be empty.".into());
    }
    let (category_key, label, color) = match submission.category {
        FeedbackCategory::Bug => ("bug", "Bug Report", 0xe57373u32),
        FeedbackCategory::Feature => ("feature", "Feature Request", 0x4ade80u32),
        FeedbackCategory::Ui => ("ui", "UI / UX", 0x60a5fau32),
        FeedbackCategory::Data => ("data", "Data / Builds", 0xe6b968u32),
        FeedbackCategory::Other => ("other", "Feedback", 0xa1a1aau32),
    };
    let author_name = submission
        .author
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Anonymous");
    let description = if message.chars().count() > 1900 {
        let truncated: String = message.chars().take(1900).collect();
        format!("{truncated}…")
    } else {
        message.to_string()
    };
    let diagnostics = if submission.include_diagnostics {
        format!(
            "v{app_version} ({runtime_label}) · Patch {} · Phase {:?} · OS {}",
            snap.patch,
            snap.phase,
            std::env::consts::OS
        )
    } else {
        String::new()
    };

    if let Some(webhook_url) = cfg
        .feedback_webhook_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
    {
        if !webhook_url.starts_with("https://discord.com/api/webhooks/")
            && !webhook_url.starts_with("https://discordapp.com/api/webhooks/")
        {
            return Err(
                "Invalid Discord webhook URL (must start with https://discord.com/api/webhooks/)."
                    .into(),
            );
        }
        let mut fields = vec![
            serde_json::json!({ "name": "Category", "value": label, "inline": true }),
            serde_json::json!({ "name": "From", "value": author_name, "inline": true }),
        ];
        if !diagnostics.is_empty() {
            fields.push(serde_json::json!({
                "name": "Diagnostics",
                "value": format!("`{diagnostics}`"),
                "inline": false
            }));
        }
        let payload = serde_json::json!({
            "username": "diff feedback",
            "embeds": [{
                "title": format!("[{label}] User Feedback"),
                "description": description,
                "color": color,
                "fields": fields,
            }]
        });
        let resp = client
            .post(webhook_url)
            .json(&payload)
            .send()
            .await
            .map_err(|_| "Failed to reach Discord. Check your connection.".to_string())?;
        if !resp.status().is_success() {
            return Err(format!(
                "Discord rejected feedback (HTTP {}).",
                resp.status().as_u16()
            ));
        }
        return Ok(());
    }

    let endpoint = option_env!("DIFF_FEEDBACK_ENDPOINT")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_FEEDBACK_ENDPOINT);
    let payload = serde_json::json!({
        "category": category_key,
        "message": description,
        "author": author_name,
        "diagnostics": diagnostics,
    });
    let resp = client
        .post(endpoint)
        .json(&payload)
        .send()
        .await
        .map_err(|_| "Failed to reach the feedback service.".to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "Feedback service returned HTTP {}.",
            resp.status().as_u16()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::AppPhase;

    #[tokio::test]
    async fn rejects_empty_feedback_and_invalid_discord_webhook() {
        let client = reqwest::Client::new();
        let snap = StateSnapshot {
            patch: "15.24.1".into(),
            phase: AppPhase::Disconnected,
            mock_mode: true,
            draft: None,
            live_game: None,
        };
        let empty = FeedbackSubmission {
            category: FeedbackCategory::Bug,
            message: "   ".into(),
            author: None,
            include_diagnostics: false,
        };
        assert!(
            submit_feedback(
                &client,
                &UserConfig::default(),
                &snap,
                "0.2.4",
                "test",
                empty
            )
            .await
            .is_err()
        );

        let bad_cfg = UserConfig {
            feedback_webhook_url: Some("https://evil.example.com/hook".into()),
            ..Default::default()
        };
        let valid_msg = FeedbackSubmission {
            category: FeedbackCategory::Feature,
            message: "Improve overlay memory".into(),
            author: Some("Tester".into()),
            include_diagnostics: true,
        };
        let err = submit_feedback(&client, &bad_cfg, &snap, "0.2.4", "test", valid_msg)
            .await
            .unwrap_err();
        assert!(err.contains("Invalid Discord webhook URL"));
    }
}
