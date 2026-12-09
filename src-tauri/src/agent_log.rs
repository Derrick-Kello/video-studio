//! Turns an agent's streaming JSON events (Claude Code stream-json, Codex --json, OpenCode --format json)
//! into readable activity lines: the skills it opens, the commands it runs, the files it writes, what it says.
//! Lines that are not JSON pass through unchanged, so any other agent still shows its raw output.

use serde_json::Value;

const MAX_TEXT: usize = 1200;

fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push_str("...");
    out
}

/// The skill folder a path points into, e.g. ".claude/skills/hyperframes/SKILL.md" -> "hyperframes".
fn skill_in_path(path: &str) -> Option<String> {
    let rest = &path[path.find("skills/")? + "skills/".len()..];
    let name = rest.split('/').next()?;
    (!name.is_empty() && rest.contains('/')).then(|| name.to_string())
}

fn tool_line(name: &str, input: &Value) -> String {
    let field = |keys: &[&str]| keys.iter().find_map(|k| input[*k].as_str()).unwrap_or("").to_string();
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "skill" => format!("skill: {}", field(&["skill", "name", "command"])),
        "bash" | "shell" | "exec" | "run_shell_command" => format!("$ {}", clip(&field(&["command", "cmd"]), 300)),
        "read" | "read_file" | "view" => {
            let path = field(&["file_path", "path", "filePath", "absolute_path"]);
            match skill_in_path(&path) {
                Some(skill) if path.ends_with("SKILL.md") => format!("skill: {skill} (reading its SKILL.md)"),
                _ => format!("read: {path}"),
            }
        }
        "write" | "edit" | "multiedit" | "write_file" | "replace" | "str_replace_editor" | "patch" => {
            format!("write: {}", field(&["file_path", "path", "filePath"]))
        }
        _ => format!("{name}: {}", clip(&input.to_string(), 160)),
    }
}

/// Readable lines for one line of agent output. Noise (hooks, thinking, rate limits) becomes nothing.
pub fn describe(line: &str) -> Vec<String> {
    let Ok(j) = serde_json::from_str::<Value>(line) else { return vec![line.to_string()] };
    if !j.is_object() {
        return vec![line.to_string()];
    }
    let kind = j["type"].as_str().unwrap_or("");
    // Claude Code
    if kind == "system" && j["subtype"] == "init" {
        let n = j["skills"].as_array().map(|a| a.len()).unwrap_or(0);
        let model = j["model"].as_str().unwrap_or("default model");
        return vec![format!("agent started on {model} with {n} skills loaded")];
    }
    if kind == "assistant" {
        return j["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| match c["type"].as_str()? {
                "text" => Some(format!("agent: {}", clip(c["text"].as_str()?, MAX_TEXT))),
                "tool_use" => Some(tool_line(c["name"].as_str()?, &c["input"])),
                _ => None,
            })
            .collect();
    }
    if kind == "result" {
        let secs = j["duration_ms"].as_f64().unwrap_or(0.0) / 1000.0;
        let cost = j["total_cost_usd"].as_f64().map(|c| format!(", ${c:.2}")).unwrap_or_default();
        if j["is_error"] == true {
            return vec![format!("agent error: {}", clip(j["result"].as_str().unwrap_or(""), MAX_TEXT))];
        }
        return vec![format!("agent finished in {secs:.0}s{cost}")];
    }
    // Antigravity CLI: {"event": "step_update" | "result", <event>: {...}}. Its text arrives in small deltas,
    // so only tool steps and the final response are shown.
    if let Some(event) = j["event"].as_str() {
        let body = &j[event];
        return match event {
            "init" => vec!["agent started (Antigravity)".into()],
            "step_update" if body["step_type"] == "tool" => {
                let name = body["tool_name"].as_str().or(body["tool_info"]["name"].as_str()).unwrap_or("tool");
                vec![tool_line(name, &body["tool_info"]["parameters"])]
            }
            "result" => {
                let text = body["response"].as_str().unwrap_or("");
                if body["status"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("error")) || body["error"].is_object() {
                    vec![format!("agent error: {}", clip(body["error"]["message"].as_str().unwrap_or(text), MAX_TEXT))]
                } else {
                    let secs = body["duration_seconds"].as_f64().map(|d| format!(" in {d:.0}s")).unwrap_or_default();
                    vec![format!("agent: {}", clip(text, MAX_TEXT)), format!("agent finished{secs}")]
                }
            }
            _ => vec![],
        };
    }
    // Codex
    if kind == "item.completed" {
        let item = &j["item"];
        return match item["type"].as_str().unwrap_or("") {
            "command_execution" => vec![tool_line("bash", item)],
            "agent_message" => vec![format!("agent: {}", clip(item["text"].as_str().unwrap_or(""), MAX_TEXT))],
            "file_change" => item["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| Some(format!("write: {}", c["path"].as_str()?)))
                .collect(),
            _ => vec![],
        };
    }
    // OpenCode
    let part = &j["part"];
    if part.is_object() {
        if let Some(tool) = part["tool"].as_str() {
            return if part["state"]["status"] == "completed" || part["state"]["status"].is_null() {
                vec![tool_line(tool, &part["state"]["input"])]
            } else {
                vec![]
            };
        }
        if part["type"] == "text" {
            if let Some(text) = part["text"].as_str() {
                return vec![format!("agent: {}", clip(text, MAX_TEXT))];
            }
        }
    }
    vec![]
}

/// Whether a described line says the agent ran out of usage (plan limit, rate limit, quota, credits).
/// Tool lines are ignored so a command or file that mentions "quota" never counts.
pub fn is_limit(line: &str) -> bool {
    if ["$ ", "write: ", "read: ", "skill: "].iter().any(|p| line.starts_with(p)) {
        return false;
    }
    let l = line.to_ascii_lowercase();
    // Claude Code says "You've hit your 5-hour limit", "hit your weekly limit" and so on.
    if let Some(i) = l.find("hit your ") {
        if l[i..].chars().take(40).collect::<String>().contains("limit") {
            return true;
        }
    }
    // The agent's own words only count when they are the stop message itself.
    let phrases: &[&str] = if l.starts_with("agent: ") {
        &["usage limit reached", "hit your usage limit", "hit your limit", "out of credits"]
    } else {
        &["usage limit", "rate limit", "rate_limit", "ratelimit", "quota", "limit reached", "limit exceeded",
          "out of credits", "insufficient credit", "credit balance", "too many requests", "hit your limit"]
    };
    phrases.iter().any(|p| l.contains(p))
}

/// The skill named by a described line, if it is a skill line.
pub fn skill_of(line: &str) -> Option<String> {
    let rest = line.strip_prefix("skill: ")?;
    let name = rest.split_whitespace().next()?;
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_claude_stream_events() {
        assert_eq!(describe(r#"{"type":"system","subtype":"init","model":"opus","skills":["a","b"]}"#), ["agent started on opus with 2 skills loaded"]);
        let tools = describe(r#"{"type":"assistant","message":{"content":[
            {"type":"tool_use","name":"Skill","input":{"skill":"hyperframes"}},
            {"type":"tool_use","name":"Read","input":{"file_path":"/x/.claude/skills/onetake/SKILL.md"}},
            {"type":"tool_use","name":"Bash","input":{"command":"npx remotion render Generated out.mp4"}},
            {"type":"tool_use","name":"Write","input":{"file_path":"src/Generated.tsx"}},
            {"type":"text","text":"Done."}]}}"#);
        assert_eq!(tools, [
            "skill: hyperframes",
            "skill: onetake (reading its SKILL.md)",
            "$ npx remotion render Generated out.mp4",
            "write: src/Generated.tsx",
            "agent: Done.",
        ]);
        assert_eq!(describe(r#"{"type":"result","duration_ms":61000,"total_cost_usd":0.4,"is_error":false}"#), ["agent finished in 61s, $0.40"]);
        assert!(describe(r#"{"type":"system","subtype":"hook_started"}"#).is_empty());
    }

    #[test]
    fn describes_antigravity_stream_events() {
        assert_eq!(describe(r#"{"event":"step_update","step_update":{"step_type":"tool","tool_name":"run_shell_command","tool_info":{"parameters":{"command":"ffmpeg -i a.mp4"}}}}"#), ["$ ffmpeg -i a.mp4"]);
        assert!(describe(r#"{"event":"step_update","step_update":{"step_type":"agent_response","text_delta":"Hel"}}"#).is_empty());
        assert_eq!(describe(r#"{"event":"result","result":{"status":"success","response":"Done.","duration_seconds":12}}"#), ["agent: Done.", "agent finished in 12s"]);
        assert!(is_limit(&describe(r#"{"event":"result","result":{"status":"ERROR","error":{"message":"Quota exceeded"}}}"#)[0]));
    }

    #[test]
    fn spots_usage_limits_but_not_tool_lines() {
        assert!(is_limit("agent error: Claude AI usage limit reached|1765400000"));
        assert!(is_limit("ERROR: You've hit your usage limit. Try again later."));
        assert!(is_limit("Error: 429 Too Many Requests"));
        assert!(is_limit("agent: Claude usage limit reached. Your limit will reset at 5pm."));
        assert!(is_limit("agent: You've hit your 5-hour limit · resets 1:20am (Africa/Accra)"));
        assert!(is_limit("agent: You've hit your weekly limit"));
        assert!(!is_limit("agent: I added a rate limit note to the script"));
        assert!(!is_limit("$ grep quota notes.md"));
        assert!(!is_limit("write: src/RateLimit.tsx"));
    }

    #[test]
    fn describes_codex_and_opencode_and_passes_raw_text() {
        assert_eq!(describe(r#"{"type":"item.completed","item":{"type":"command_execution","command":"ls"}}"#), ["$ ls"]);
        assert_eq!(describe(r#"{"type":"tool_use","part":{"tool":"read","state":{"status":"completed","input":{"filePath":"a/skills/lemo-opuscar/SKILL.md"}}}}"#), ["skill: lemo-opuscar (reading its SKILL.md)"]);
        assert_eq!(describe("plain output"), ["plain output"]);
        assert_eq!(skill_of("skill: onetake (reading its SKILL.md)").as_deref(), Some("onetake"));
        assert_eq!(skill_of("$ ls"), None);
    }
}
