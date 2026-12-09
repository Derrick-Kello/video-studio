mod agent_log;
mod clipforge;
mod clips;
mod export;
mod ffmpeg;
mod footage;
mod proc;
mod jobs;
mod providers;
mod ranking;
mod resources;
mod series;
mod setup;
mod timeline;
mod workspace;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> impl std::future::Future<Output = Result<T, String>> {
    async move { tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())? }
}

fn tool(name: &str) -> Result<String, String> {
    proc::which(name).ok_or_else(|| format!("{name} was not found on PATH; install it and restart Video Studio"))
}

/// Ensures node_modules exists before Remotion runs.
async fn ensure_npm(app: &AppHandle) -> Result<(), String> {
    let root = workspace::root();
    if root.join("node_modules").join("remotion").exists() {
        return Ok(());
    }
    proc::run(app, &tool("npm")?, &["install".into(), "--no-fund".into(), "--no-audit".into()], &root, &[]).await
}

async fn remotion_render(app: &AppHandle, out_rel: &str, vertical: bool) -> Result<(), String> {
    ensure_npm(app).await?;
    let mut args: Vec<String> = vec!["remotion".into(), "render".into(), "Generated".into(), out_rel.into()];
    if vertical {
        args.extend(["--width=1080".into(), "--height=1920".into()]);
    }
    proc::run(app, &tool("npx")?, &args, &workspace::root(), &[]).await
}

#[tauri::command]
async fn info() -> Result<Value, String> {
    let ollama = blocking(|| Ok(providers::ollama_models())).await?;
    let tools: Vec<Value> = ["ffmpeg", "ffprobe", "node", "npx", "git"].map(|t| json!({ "name": t, "path": proc::which(t) })).into();
    Ok(json!({
        "workspace": workspace::root(),
        "clis": providers::detect_clis(),
        "claudeAccounts": providers::claude_accounts(),
        "clipforgeChannel": clipforge::channel(),
        "platforms": export::PLATFORMS.iter().map(|(id, name, vertical, max)| json!({ "id": id, "name": name, "vertical": vertical, "maxSecs": max })).collect::<Vec<_>>(),
        "promptsDir": workspace::prompts_dir(),
        "tools": tools,
        "ollama": ollama,
        "skills": workspace::installed_skills(),
        "skillSources": workspace::SKILL_SOURCES.iter().map(|(repo, _)| repo).collect::<Vec<_>>(),
    }))
}

#[tauri::command]
async fn agent_models(id: String) -> Result<Vec<String>, String> {
    blocking(move || Ok(providers::agent_models(&id))).await
}

#[tauri::command]
fn installers() -> Vec<setup::Installer> {
    setup::INSTALLERS.to_vec()
}

/// Runs an agent's official installer (from the fixed list in setup.rs), then picks up its new PATH.
#[tauri::command]
async fn install_agent(app: AppHandle, id: String) -> Result<(), String> {
    let installer = setup::find(&id).ok_or("unknown tool")?;
    let (program, args) = setup::install_command(installer, std::env::consts::OS)
        .ok_or_else(|| format!("{} installs from its website on this computer: {}", installer.name, installer.docs))?;
    proc::log(&app, format!("installing {}...", installer.name));
    proc::run(&app, program, &args, &workspace::root(), &[]).await?;
    // Installers add folders like ~/.local/bin to the shell profile; read it again so the new command is found.
    proc::inherit_shell_path();
    proc::log(&app, format!("{} installed. Sign in next, then it shows as ready.", installer.name));
    Ok(())
}

/// Opens a terminal running the agent's sign-in command; signing in is interactive.
#[tauri::command]
fn signin_agent(id: String) -> Result<(), String> {
    let installer = setup::find(&id).ok_or("unknown tool")?;
    let command = installer.signin.ok_or("this tool needs no sign-in")?;
    let (program, args) = setup::terminal_command(command, std::env::consts::OS);
    std::process::Command::new(program).args(&args).spawn().map(|_| ()).map_err(|e| format!("could not open a terminal: {e}"))
}

#[tauri::command]
fn skills_all() -> Vec<workspace::SkillInfo> {
    workspace::all_skills()
}

#[tauri::command]
fn skill_toggle(name: String, on: bool) -> Result<(), String> {
    workspace::set_enabled(&name, on)
}

#[tauri::command]
fn skill_remove(name: String) -> Result<(), String> {
    workspace::remove_mine(&name)
}

#[tauri::command]
async fn skill_add_github(app: AppHandle, repo: String) -> Result<Vec<String>, String> {
    let names = workspace::add_github(&app, &repo).await?;
    proc::log(&app, format!("added your skill{}: {}", if names.len() == 1 { "" } else { "s" }, names.join(", ")));
    Ok(names)
}

#[tauri::command]
fn skill_add_folder(app: AppHandle, path: String) -> Result<Vec<String>, String> {
    let names = workspace::add_folder(std::path::Path::new(&path))?;
    proc::log(&app, format!("added your skill{}: {}", if names.len() == 1 { "" } else { "s" }, names.join(", ")));
    Ok(names)
}

#[tauri::command]
async fn install_skills(app: AppHandle) -> Result<Vec<String>, String> {
    workspace::install_skills(&app).await
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Provider {
    Cli { id: String, model: Option<String>, account: Option<String> },
    Ollama { model: String },
}

use jobs::{Job, Thumbnail};

#[derive(Deserialize)]
struct GenerateRequest {
    provider: Provider,
    idea: String,
    /// Platform ids from export::PLATFORMS.
    platforms: Vec<String>,
    #[serde(default)]
    thumbnail: Thumbnail,
    /// Series slug when this is the next episode of a series.
    #[serde(default)]
    series: Option<String>,
    /// Files to use in the video or study as references.
    #[serde(default)]
    resources: Vec<resources::Resource>,
    /// The creator's own recordings to edit, instead of making a video from scratch.
    #[serde(default)]
    footage: Option<footage::FootageEdit>,
}

#[derive(Serialize)]
struct Generated {
    path: String,
}

#[derive(Serialize)]
struct Variant {
    path: String,
    platforms: Vec<String>,
}

#[derive(Serialize)]
struct GenerateResult {
    path: String,
    variants: Vec<Variant>,
}

/// Jobs with an agent working on them right now, so one is never continued twice at once.
static RUNNING: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Runs a coding agent headless in the studio, on the chosen Claude account when there is one.
/// Appends the readable activity to `activity` when given. The bool is true when the agent
/// reported a usage, rate or credit limit.
async fn run_agent(app: &AppHandle, id: &str, model: Option<&str>, account: Option<String>, prompt: &str, activity: Option<std::path::PathBuf>) -> (Result<(), String>, bool) {
    let Some(bin) = providers::AGENT_CLIS.iter().find(|(i, _, _)| *i == id).map(|(_, _, b)| *b) else { return (Err("unknown agent".into()), false) };
    let Some(args) = providers::agent_args(id, prompt, model) else { return (Err("unknown agent".into()), false) };
    // Only folders we listed ourselves may be passed as CLAUDE_CONFIG_DIR.
    let account = account.filter(|_| id == "claude");
    if let Some(dir) = &account {
        if !providers::claude_accounts().iter().any(|a| a.dir.as_deref() == Some(dir)) {
            return (Err("unknown Claude account".into()), false);
        }
    }
    let bin = match tool(bin) {
        Ok(b) => b,
        Err(e) => return (Err(e), false),
    };
    // The studio's own tools (earshot) come first on PATH so skills that call them work.
    // Agents may pull Creative Commons footage and research videos, so yt-dlp must be on their PATH.
    if let Err(e) = blocking(workspace::ensure_ytdlp).await {
        proc::log(app, format!("yt-dlp is not ready, so the agent cannot download videos: {e}"));
    }
    let path = workspace::agent_path();
    let mut envs: Vec<(&str, &str)> = vec![("PATH", path.as_str())];
    envs.extend(account.as_deref().map(|d| ("CLAUDE_CONFIG_DIR", d)));

    let skills = workspace::installed_skills();
    let who = format!("{id}{}{}", model.map(|m| format!(" ({m})")).unwrap_or_default(), account.as_deref().map(|_| " on the chosen account").unwrap_or(""));
    proc::log(app, format!("starting {who} with {} skills on offer: {}", skills.len(), skills.join(", ")));
    use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};
    let used = Arc::new(Mutex::new(std::collections::BTreeSet::<String>::new()));
    let limited = Arc::new(AtomicBool::new(false));
    let file = activity.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(Mutex::new).map(Arc::new);
    let (seen, hit, out) = (used.clone(), limited.clone(), file.clone());
    let map: proc::LineMap = Arc::new(move |line: &str| {
        let lines = agent_log::describe(line);
        for l in &lines {
            if let Some(skill) = agent_log::skill_of(l) {
                seen.lock().unwrap().insert(skill);
            }
            if agent_log::is_limit(l) {
                hit.store(true, Ordering::Relaxed);
            }
            if let Some(f) = &out {
                use std::io::Write;
                let _ = writeln!(f.lock().unwrap(), "{l}");
            }
        }
        lines
    });
    let result = proc::run_mapped(app, &bin, &args, &workspace::root(), &envs, map).await;
    let used: Vec<String> = used.lock().unwrap().iter().cloned().collect();
    proc::log(app, if used.is_empty() { "skills used: none opened".to_string() } else { format!("skills used: {}", used.join(", ")) });
    let limited = limited.load(Ordering::Relaxed);
    if limited {
        proc::log(app, format!("{id} hit a usage limit"));
    }
    (result, limited)
}

/// Turns a request into a saved job and runs it.
#[tauri::command]
async fn generate(app: AppHandle, req: GenerateRequest) -> Result<GenerateResult, String> {
    let plan = export::plan(&req.platforms)?;
    // A series episode gets its number, its file name and the Series Context Protocol.
    let episode = match &req.series {
        Some(slug) => {
            let dir = workspace::series_dir();
            let n = series::next_episode(&dir, slug)?;
            Some((slug.clone(), n, series::context(&dir, slug, n, &workspace::prompt("series"))?))
        }
        None => None,
    };
    let footage = req.footage.clone().filter(|f| !f.files.is_empty());
    let idea = match (req.idea.trim(), &episode) {
        ("", None) if footage.is_some() => "Edit the creator's footage into a finished video.".to_string(),
        ("", None) => return Err("describe the video first".into()),
        ("", Some(_)) => "Make the next episode: follow the bible's pattern and pick up the open threads.".to_string(),
        (idea, _) => idea.to_string(),
    };
    let out_rel = match &episode {
        Some((slug, n, _)) => format!("renders/{slug}-ep{n:02}-{}.mp4", now()),
        None => format!("renders/video-{}.mp4", now()),
    };
    let id = std::path::Path::new(&out_rel).file_stem().unwrap().to_string_lossy().into_owned();
    let resources_brief = attach_resources(&app, &req.resources, &id).await?;
    if let Some((slug, n, _)) = &episode {
        proc::log(&app, format!("episode {n} of {slug}: the agent gets the bible, {} earlier episode notes and the series protocol", n - 1));
    }
    let (w, h) = if plan.vertical_master { (1080, 1920) } else { (1920, 1080) };
    let out_abs = workspace::root().join(&out_rel);
    // Footage: cut the pauses with FFmpeg first. When that is all that was asked, it is the whole job.
    let mut footage_brief = String::new();
    if let Some(f) = &footage {
        if f.cut_only() {
            let mut segments = vec![];
            for file in &f.files {
                segments.extend(speech_segments(&app, file, f.cut_pauses, f.tight).await?.0);
            }
            let ffprobe = tool("ffprobe")?;
            let out2 = out_abs.clone();
            let args = blocking(move || timeline::args(&segments, w, h, &out2, |p| timeline::probe_has_audio(&ffprobe, p))).await?;
            proc::run(&app, &tool("ffmpeg")?, &args, &workspace::root(), &[]).await?;
            proc::log(&app, "footage joined with its pauses cut; no agent was needed");
        } else {
            footage_brief = prepare_footage(&app, f, &id, w, h).await?;
        }
    }
    let template = workspace::prompt(if plan.vertical_master { "short-form" } else { "long-form" });
    let template = match &footage {
        Some(_) => format!("{}\n\n{template}", workspace::prompt("footage-edit")),
        None => template,
    };
    let resources_brief = format!("{footage_brief}{resources_brief}");
    let thumbnail_rules = workspace::prompt("thumbnail");
    let wants_thumbnail = !plan.vertical_master; // Shorts, TikTok and Reels pick a frame themselves
    let brief = providers::agent_brief(&providers::Brief {
        idea: &idea,
        series_context: episode.as_ref().map(|(_, _, ctx)| ctx.as_str()),
        resources: &resources_brief,
        template: &template,
        vertical: plan.vertical_master,
        out_rel: &out_rel,
        skill_index: &workspace::skill_index(),
        thumbnail_rules: (wants_thumbnail && matches!(req.thumbnail, Thumbnail::Same)).then_some(thumbnail_rules.as_str()),
        pick_short_clip: !plan.vertical_cut_for.is_empty(),
    });
    let series_ctx = episode.as_ref().map(|(_, _, c)| format!("{c}\n\n")).unwrap_or_default();
    let mut job = Job {
        id,
        created: now(),
        ollama_user: format!("{series_ctx}{template}\n\nMake this video: {idea}\n\n{resources_brief}"),
        idea,
        out_rel,
        vertical: plan.vertical_master,
        cut_for: plan.vertical_cut_for,
        cut_max: plan.cut_max_secs,
        series: episode.map(|(slug, n, _)| (slug, n)),
        wants_thumbnail,
        thumbnail: req.thumbnail,
        resources_brief,
        brief,
        status: "running".into(),
        message: String::new(),
        attempts: vec![],
    };
    jobs::save(&workspace::root(), &job)?;
    // A video that already exists (footage that only needed its pauses cut) goes straight to the finishing steps.
    let skip_agent = out_abs.exists();
    run_job(&app, &mut job, &req.provider, skip_agent).await
}

/// The parts of one recording to keep: speech only when cutting pauses, else all of it. Also returns its length.
async fn speech_segments(app: &AppHandle, file: &str, cut_pauses: bool, tight: bool) -> Result<(Vec<timeline::Segment>, f64), String> {
    let ffprobe = tool("ffprobe")?;
    let ffmpeg = tool("ffmpeg")?;
    let path = file.to_string();
    let (duration, stderr) = blocking(move || {
        let out = std::process::Command::new(&ffprobe).args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", &path]).output().map_err(|e| e.to_string())?;
        let duration: f64 = String::from_utf8_lossy(&out.stdout).trim().parse().map_err(|_| format!("could not read the length of {path}"))?;
        let stderr = if cut_pauses {
            let det = std::process::Command::new(&ffmpeg).args(footage::detect_args(&path, tight)).output().map_err(|e| e.to_string())?;
            String::from_utf8_lossy(&det.stderr).into_owned()
        } else {
            String::new()
        };
        Ok((duration, stderr))
    })
    .await?;
    let ranges = if cut_pauses {
        let (_, _, pad) = footage::settings(tight);
        footage::keep_ranges(duration, &footage::parse_silences(&stderr, duration), pad)
    } else {
        vec![(0.0, duration)]
    };
    let kept: f64 = ranges.iter().map(|(a, b)| b - a).sum();
    let name = std::path::Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if cut_pauses {
        proc::log(app, format!("{name}: {} pauses cut, {:.0}s down to {:.0}s", ranges.len().saturating_sub(1), duration, kept));
    }
    Ok((ranges.into_iter().map(|(start, end)| timeline::Segment { input: file.to_string(), start, end }).collect(), kept))
}

/// Tightens each recording into the studio and returns the brief section that hands them to the agent.
async fn prepare_footage(app: &AppHandle, f: &footage::FootageEdit, job: &str, w: u32, h: u32) -> Result<String, String> {
    let root = workspace::root();
    let rel_dir = format!("public/resources/{job}");
    std::fs::create_dir_all(root.join(&rel_dir)).map_err(|e| e.to_string())?;
    let mut lines = vec![];
    for (i, file) in f.files.iter().enumerate() {
        let (segments, kept) = speech_segments(app, file, f.cut_pauses, f.tight).await?;
        let rel = format!("{rel_dir}/footage-{:02}.mp4", i + 1);
        let ffprobe = tool("ffprobe")?;
        let out = root.join(&rel);
        let args = blocking(move || timeline::args(&segments, w, h, &out, |p| timeline::probe_has_audio(&ffprobe, p))).await?;
        proc::run(app, &tool("ffmpeg")?, &args, &root, &[]).await?;
        let cut = if f.cut_pauses { ", pauses already cut" } else { "" };
        lines.push(format!("- {rel} ({kept:.0}s{cut}). In Remotion: <OffthreadVideo src={{staticFile(\"{}\")}} />", rel.trim_start_matches("public/")));
    }
    let asked: Vec<&str> = [(f.captions, "captions"), (f.graphics, "motion graphics"), (f.sound, "music and sound effects")]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, what)| *what)
        .collect();
    let notes = if f.notes.trim().is_empty() { String::new() } else { format!("The creator's notes: \"{}\".\n", f.notes.trim()) };
    Ok(format!(
        "The creator's footage, in order (play it in this order unless the notes say otherwise):\n{}\n\
         Add to it: {}.\n{notes}\n",
        lines.join("\n"),
        if asked.is_empty() { "nothing beyond the notes".to_string() } else { asked.join(", ") },
    ))
}

/// Runs (or continues) a job with a provider, then the finishing steps. Records every outcome on the job,
/// so a stopped job can be continued later by another agent, model or account.
async fn run_job(app: &AppHandle, job: &mut Job, provider: &Provider, continuing: bool) -> Result<GenerateResult, String> {
    let root = workspace::root();
    {
        let mut running = RUNNING.lock().unwrap();
        if !running.insert(job.id.clone()) {
            return Err("this job is already running".into());
        }
    }
    let result = run_job_inner(app, job, provider, continuing).await;
    RUNNING.lock().unwrap().remove(&job.id);
    if let Err(e) = &result {
        if job.status == "running" {
            job.status = "stopped".into();
            job.message = e.clone();
        }
    }
    jobs::save(&root, job)?;
    result
}

async fn run_job_inner(app: &AppHandle, job: &mut Job, provider: &Provider, continuing: bool) -> Result<GenerateResult, String> {
    let root = workspace::root();
    let video = root.join(&job.out_rel);
    job.status = "running".into();
    jobs::save(&root, job)?;

    // A continued job whose video already exists only needs the finishing steps.
    if !(continuing && video.exists()) {
        let (label, outcome) = match provider {
            Provider::Cli { id, model, account } => {
                let label = format!("{id}{}", model.as_deref().filter(|m| !m.is_empty()).map(|m| format!(" ({m})")).unwrap_or_default());
                let mut prompt = job.brief.clone();
                if continuing {
                    let since = job.created.saturating_sub(5);
                    let activity = std::fs::read_to_string(jobs::activity_path(&root, &job.id)?).unwrap_or_default();
                    prompt += &jobs::continuation(job, &jobs::tail(&activity, 40), &jobs::changed_files(&root, since, 60));
                    proc::log(app, format!("continuing {} with {label}: it gets the brief, the files made so far and the last steps", job.id));
                }
                let (res, limited) = run_agent(app, id, model.as_deref(), account.clone(), &prompt, Some(jobs::activity_path(&root, &job.id)?)).await;
                (label, if video.exists() { Ok(()) } else if limited { Err(("limit", res.err().unwrap_or_else(|| "usage limit".into()))) } else { Err(("stopped", res.err().unwrap_or_else(|| format!("the agent finished but {} was not created", job.out_rel)))) })
            }
            Provider::Ollama { model } => {
                let label = format!("ollama {model}");
                let res = ollama_scene(app, model, job, &video).await;
                (label, res.map_err(|e| ("stopped", e)))
            }
        };
        job.attempts.push(jobs::Attempt { agent: label.clone(), at: now(), outcome: match &outcome { Ok(()) => "made the video".into(), Err(("limit", _)) => "limit".into(), Err((_, e)) => format!("stopped: {e}") } });
        if let Err((kind, e)) = outcome {
            job.status = kind.into();
            job.message = e.clone();
            jobs::save(&root, job)?;
            return Err(if kind == "limit" {
                format!("{label} hit its usage limit. Pick another model or Claude account on Create and press Continue on the unfinished job.")
            } else {
                format!("{e}. You can continue this job with another model on Create.")
            });
        }
    }

    if let Some((slug, n)) = &job.series {
        let title = export::read(&video).map(|m| m.title).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Episode {n}"));
        if series::ensure_note(&workspace::series_dir(), slug, *n, &title, &job.idea)? {
            proc::log(app, format!("the agent skipped the episode note, so a short one was saved to series/{slug}/episodes/{n:02}.md; add details there for better continuity"));
        }
    }
    if job.wants_thumbnail {
        make_thumbnail(app, &job.thumbnail, &job.out_rel, &job.resources_brief).await;
    }

    // Generate once: every vertical platform shares one cut fitted from the 16:9 master.
    let mut variants = vec![];
    if !job.cut_for.is_empty() {
        let (start, end) = export::short_clip(&video, job.cut_max);
        let cut = root.join(format!("{}-vertical.mp4", job.out_rel.trim_end_matches(".mp4")));
        proc::log(app, format!("fitting {start:.0}s to {end:.0}s into 9:16 for {}", job.cut_for.join(", ")));
        let args = ffmpeg::fit_args(&video.to_string_lossy(), &cut, 1080, 1920, start, end);
        proc::run(app, &tool("ffmpeg")?, &args, &root, &[]).await?;
        if let Some(mut meta) = export::read(&video) {
            if job.cut_for.iter().any(|p| p == "shorts") && !meta.description.contains("#Shorts") {
                meta.description.push_str("\n#Shorts");
            }
            export::write(&cut, &meta)?;
        }
        variants.push(Variant { path: cut.to_string_lossy().into(), platforms: job.cut_for.clone() });
    }
    job.status = "done".into();
    job.message.clear();
    Ok(GenerateResult { path: video.to_string_lossy().into(), variants })
}

/// A local Ollama model writes one Remotion scene, which the studio renders.
async fn ollama_scene(app: &AppHandle, model: &str, job: &Job, video: &std::path::Path) -> Result<(), String> {
    proc::log(app, format!("asking {model} for a Remotion scene..."));
    let system = providers::remotion_system_prompt(&workspace::skills_dir());
    let (m, user) = (model.to_string(), job.ollama_user.clone());
    let reply = blocking(move || providers::ollama_chat(&m, &system, &user)).await?;
    let code = providers::extract_code(&reply);
    if !code.contains("export const Generated") {
        return Err("the model did not return a Generated component; try again or a stronger model".into());
    }
    std::fs::write(workspace::root().join("src/Generated.tsx"), code).map_err(|e| e.to_string())?;
    proc::log(app, "wrote src/Generated.tsx, rendering...");
    remotion_render(app, &job.out_rel, job.vertical).await?;
    describe_with_ollama(app, model.to_string(), job.idea.clone(), video.to_path_buf()).await;
    Ok(())
}

#[derive(Serialize)]
struct JobSummary {
    id: String,
    idea: String,
    status: String,
    message: String,
    last_agent: String,
    at: u64,
    running: bool,
}

/// Claude Code session transcripts for the studio folder, across the default login and every account.
fn claude_transcripts() -> Vec<std::path::PathBuf> {
    // Claude Code names a project's folder after its path with separators turned into dashes.
    let key: String = workspace::root().to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut seen = std::collections::BTreeSet::new();
    providers::claude_accounts()
        .iter()
        .map(|a| a.dir.as_ref().map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".claude")).join("projects").join(&key))
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| seen.insert(p.file_name().map(|n| n.to_owned())))
        .collect()
}

/// Jobs that stopped before finishing (usage limit, error, the app closing), newest first.
/// The first call also recovers runs that stopped before jobs were saved, from Claude Code's transcripts.
#[tauri::command]
async fn jobs_unfinished() -> Vec<JobSummary> {
    static RECOVERED: std::sync::Once = std::sync::Once::new();
    let _ = blocking(|| {
        RECOVERED.call_once(|| {
            let _ = jobs::recover(&workspace::root(), &claude_transcripts());
        });
        Ok(())
    })
    .await;
    let running = RUNNING.lock().unwrap().clone();
    jobs::unfinished(&workspace::root())
        .into_iter()
        .take(12)
        .map(|j| {
            let last = j.attempts.last();
            JobSummary {
                running: running.contains(&j.id),
                last_agent: last.map(|a| a.agent.clone()).unwrap_or_default(),
                at: last.map(|a| a.at).unwrap_or(j.created),
                id: j.id,
                idea: j.idea,
                status: j.status,
                message: j.message,
            }
        })
        .collect()
}

/// Continues a stopped job with whichever agent, model or account is picked now.
#[tauri::command]
async fn job_continue(app: AppHandle, id: String, provider: Provider) -> Result<GenerateResult, String> {
    let mut job = jobs::load(&workspace::root(), &id)?;
    if job.status == "done" {
        return Err("this job already finished".into());
    }
    run_job(&app, &mut job, &provider, true).await
}

#[tauri::command]
fn job_discard(id: String) -> Result<(), String> {
    let root = workspace::root();
    let mut job = jobs::load(&root, &id)?;
    if RUNNING.lock().unwrap().contains(&id) {
        return Err("this job is running".into());
    }
    job.status = "discarded".into();
    jobs::save(&root, &job)
}

/// Copies attached files into the studio and pulls frames from reference videos so agents that read
/// images can study them. Returns the prompt section describing them.
async fn attach_resources(app: &AppHandle, list: &[resources::Resource], job: &str) -> Result<String, String> {
    if list.is_empty() {
        return Ok(String::new());
    }
    let root = workspace::root();
    let staged = resources::stage(list, &root, job)?;
    proc::log(app, format!("attached {} file{}: {}", staged.len(), if staged.len() == 1 { "" } else { "s" },
        staged.iter().map(|s| format!("{} ({})", s.rel.rsplit('/').next().unwrap_or(""), if s.asset { "use in video" } else { "reference" })).collect::<Vec<_>>().join(", ")));
    for s in staged.iter().filter(|s| s.frames.is_some()) {
        let frames = s.frames.as_deref().unwrap();
        std::fs::create_dir_all(root.join(frames)).map_err(|e| e.to_string())?;
        // One frame every 4 seconds, up to 8, small enough for an agent to read.
        let args = ["-hide_banner", "-loglevel", "error", "-y", "-i", &s.rel, "-vf", "fps=1/4,scale=640:-2", "-frames:v", "8", &format!("{frames}/frame-%02d.jpg")]
            .map(String::from).to_vec();
        if let Err(e) = proc::run(app, &tool("ffmpeg")?, &args, &root, &[]).await {
            proc::log(app, format!("could not pull frames from {}: {e}", s.rel));
        }
    }
    Ok(resources::brief_section(&staged))
}

/// Best effort: the video already exists, so a thumbnail failure only logs, then falls back to a frame.
async fn make_thumbnail(app: &AppHandle, how: &Thumbnail, out_rel: &str, resources_brief: &str) {
    let video = workspace::root().join(out_rel);
    if let Thumbnail::Agent { id, model, account } = how {
        let title = export::read(&video).map(|m| m.title).unwrap_or_default();
        let brief = providers::thumbnail_brief(&workspace::prompt("thumbnail"), out_rel, &title, resources_brief);
        proc::log(app, format!("asking {id} for the thumbnail..."));
        if let (Err(e), _) = run_agent(app, id, model.as_deref(), account.clone(), &brief, None).await {
            proc::log(app, format!("thumbnail agent failed: {e}"));
        }
    }
    if export::thumbnail(&video).is_some() {
        return;
    }
    let thumb = video.with_extension("thumb.jpg");
    let edit = ffmpeg::Edit::Thumbnail { input: video.to_string_lossy().into(), at: "3".into() };
    let result = match (ffmpeg::args(&edit, &thumb, None), tool("ffmpeg")) {
        (Ok(args), Ok(bin)) => proc::run(app, &bin, &args, &workspace::root(), &[]).await,
        (Err(e), _) | (_, Err(e)) => Err(e),
    };
    if let Err(e) = result {
        proc::log(app, format!("could not save a thumbnail frame: {e}"));
    }
}

/// Ollama runs cannot write files, so ask once more for the upload metadata.
/// Best effort: the video already exists, so failures only log.
async fn describe_with_ollama(app: &AppHandle, model: String, idea: String, video: std::path::PathBuf) {
    let ask = format!("Write YouTube upload metadata for this video: {idea}\n{}", providers::METADATA_SPEC);
    let reply = blocking(move || providers::ollama_chat(&model, "Reply with one JSON object only.", &ask)).await;
    let meta = reply.ok().and_then(|r| serde_json::from_str::<export::Meta>(&providers::extract_code(&r)).ok());
    match meta {
        Some(mut m) => {
            if m.privacy.is_empty() {
                m.privacy = "private".into();
            }
            let _ = export::write(&video, &m);
        }
        None => proc::log(app, "the model did not return usable upload metadata; fill it in on the Publish page"),
    }
}

#[tauri::command]
async fn render(app: AppHandle, vertical: bool) -> Result<Generated, String> {
    let out_rel = format!("renders/video-{}.mp4", now());
    remotion_render(&app, &out_rel, vertical).await?;
    Ok(Generated { path: workspace::root().join(out_rel).to_string_lossy().into() })
}

#[tauri::command]
async fn open_studio(app: AppHandle) -> Result<(), String> {
    ensure_npm(&app).await?;
    let npx = tool("npx")?;
    tauri::async_runtime::spawn(async move {
        let r = proc::run(&app, &npx, &["remotion".into(), "studio".into()], &workspace::root(), &[]).await;
        proc::log(&app, format!("Remotion Studio stopped: {r:?}"));
    });
    Ok(())
}

#[tauri::command]
fn list_media() -> Vec<workspace::MediaFile> {
    workspace::list_renders()
}

#[tauri::command]
async fn edit(app: AppHandle, edit: ffmpeg::Edit) -> Result<Generated, String> {
    let dir = workspace::renders_dir();
    let stamp = now();
    let out = ffmpeg::output_path(&edit, &dir, stamp);
    let list_path = dir.join(format!(".concat-{stamp}.txt"));
    let list = match &edit {
        ffmpeg::Edit::Concat { inputs } => {
            std::fs::write(&list_path, ffmpeg::concat_list(inputs)).map_err(|e| e.to_string())?;
            Some(list_path.as_path())
        }
        _ => None,
    };
    let args = ffmpeg::args(&edit, &out, list)?;
    let result = proc::run(&app, &tool("ffmpeg")?, &args, &dir, &[]).await;
    let _ = std::fs::remove_file(&list_path);
    result?;
    Ok(Generated { path: out.to_string_lossy().into() })
}

/// Copies a file the user attaches to a prompt into ~/VideoStudio/attachments, so it can be previewed and
/// stays available even if the original moves. Returns the new path and its kind.
#[tauri::command]
fn add_attachment(path: String) -> Result<Value, String> {
    let src = std::path::Path::new(&path);
    if !src.is_file() {
        return Err(format!("{path} is not a file"));
    }
    let dir = workspace::root().join("attachments");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = src.file_name().ok_or("not a file")?.to_string_lossy().into_owned();
    let mut to = dir.join(&name);
    if to.exists() {
        to = dir.join(format!("{}-{name}", now()));
    }
    std::fs::copy(src, &to).map_err(|e| format!("{path}: {e}"))?;
    Ok(json!({ "path": to, "kind": resources::kind(&to), "name": name }))
}

/// Copies outside footage into the studio so it shows in the library and can be previewed.
#[tauri::command]
fn import_media(paths: Vec<String>) -> Result<usize, String> {
    let dir = workspace::renders_dir();
    for p in &paths {
        let src = std::path::Path::new(p);
        let name = src.file_name().ok_or("not a file")?;
        let mut to = dir.join(name);
        if to.exists() {
            to = dir.join(format!("{}-{}", now(), name.to_string_lossy()));
        }
        std::fs::copy(src, to).map_err(|e| format!("{p}: {e}"))?;
    }
    Ok(paths.len())
}

/// Metadata and thumbnail the agent left next to a render, for the Export form.
#[tauri::command]
fn video_meta(path: String) -> Value {
    let video = std::path::Path::new(&path);
    json!({ "meta": export::read(video), "thumbnail": export::thumbnail(video) })
}

#[tauri::command]
async fn export_for_youtube(app: AppHandle, video: String, folder: String, meta: export::Meta) -> Result<String, String> {
    let out = blocking(move || export::export(std::path::Path::new(&video), std::path::Path::new(&folder), &meta)).await?;
    proc::log(&app, format!("exported to {}", out.display()));
    Ok(out.to_string_lossy().into())
}

/// Renders the editor's timeline to a new file in renders/.
#[tauri::command]
async fn render_timeline(app: AppHandle, segments: Vec<timeline::Segment>, vertical: bool) -> Result<Generated, String> {
    let (w, h) = if vertical { (1080, 1920) } else { (1920, 1080) };
    let out = workspace::renders_dir().join(format!("edit-{}.mp4", now()));
    let ffprobe = tool("ffprobe")?;
    let out2 = out.clone();
    let args = blocking(move || timeline::args(&segments, w, h, &out2, |f| timeline::probe_has_audio(&ffprobe, f))).await?;
    proc::run(&app, &tool("ffmpeg")?, &args, &workspace::renders_dir(), &[]).await?;
    Ok(Generated { path: out.to_string_lossy().into() })
}

#[tauri::command]
fn series_list() -> Vec<series::SeriesInfo> {
    series::list(&workspace::series_dir())
}

#[tauri::command]
fn series_create(new: series::NewSeries) -> Result<series::SeriesInfo, String> {
    series::create(&workspace::series_dir(), &new)
}

#[tauri::command]
fn series_episodes(slug: String) -> Result<Value, String> {
    let dir = workspace::series_dir();
    Ok(json!({ "episodes": series::episodes(&dir, &slug)?, "next": series::next_episode(&dir, &slug)? }))
}

/// Chat ids name a folder under ~/VideoStudio/chats, so only plain characters are allowed.
fn chat_dir(id: &str) -> Result<std::path::PathBuf, String> {
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("bad chat id".into());
    }
    Ok(workspace::root().join("chats").join(id))
}

/// One chat message about a video: the picked agent does what the creator asks and replies. A changed video is
/// saved as the next version (renders/chat-<id>-v<N>.mp4); the input is never overwritten.
#[tauri::command]
async fn chat_send(app: AppHandle, chat_id: String, video: String, message: String, history: Vec<providers::ChatTurn>, provider: Provider, plan: Option<bool>) -> Result<Value, String> {
    let Provider::Cli { id, model, account } = provider else {
        return Err("chat edits need a coding agent (Claude Code, OpenCode, Codex...); local Ollama models cannot run tools".into());
    };
    if message.trim().is_empty() {
        return Err("type what you want done".into());
    }
    let plan = plan.unwrap_or(false);
    // Plan mode can start from a topic alone; edit mode needs the video.
    if !(plan && video.is_empty()) && !std::path::Path::new(&video).is_file() {
        return Err(format!("{video} is missing; import the video again"));
    }
    let dir = chat_dir(&chat_id)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if plan {
        return chat_plan(app, &chat_id, &dir, (!video.is_empty()).then_some(video.as_str()), message.trim(), &history, (id, model, account)).await;
    }
    let renders = workspace::renders_dir();
    let prefix = format!("chat-{chat_id}-v");
    let next = std::fs::read_dir(&renders).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix(&prefix)?.strip_suffix(".mp4")?.parse::<u32>().ok())
        .max().unwrap_or(0) + 1;
    let out_rel = format!("renders/{prefix}{next}.mp4");
    let brief = providers::chat_brief(&video, &out_rel, message.trim(), &history, &workspace::skill_index());

    // The agent's final words become the chat reply; read them from this run's part of the transcript.
    let activity = dir.join("activity.log");
    let before = std::fs::metadata(&activity).map(|m| m.len()).unwrap_or(0) as usize;
    let (result, limited) = run_agent(&app, &id, model.as_deref(), account, &brief, Some(activity.clone())).await;
    if limited {
        return Err(format!("{id} hit its usage limit. Pick another model or Claude account on Create and send the message again."));
    }
    let out = workspace::root().join(&out_rel);
    let log = std::fs::read_to_string(&activity).unwrap_or_default();
    let reply = log.get(before..).unwrap_or("").lines().filter_map(|l| l.strip_prefix("agent: ")).last().map(str::to_string);
    match (result, reply) {
        (Err(e), None) if !out.exists() => Err(e),
        (_, reply) => Ok(json!({
            "reply": reply.unwrap_or_else(|| if out.exists() { "Done.".into() } else { "I could not finish that; see the activity log.".into() }),
            "video": out.exists().then(|| out.to_string_lossy().into_owned()),
        })),
    }
}

/// Plan mode: the agent researches (YouTube search, transcripts, reference downloads) and writes a plan to
/// chats/<id>/plan-<N>.md instead of making a video. The plan comes back so Create can use it as the idea.
async fn chat_plan(app: AppHandle, chat_id: &str, dir: &std::path::Path, video: Option<&str>, message: &str, history: &[providers::ChatTurn], (id, model, account): (String, Option<String>, Option<String>)) -> Result<Value, String> {
    // Copies updated from an older version lack the planning skills until Setup's Update All; fetch them now.
    if !workspace::root().join(".claude/skills/yt-viral").exists() {
        if let Err(e) = workspace::install_skills(&app).await {
            proc::log(&app, format!("could not install the planning skills: {e}"));
        }
    }
    let n = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("plan-")).count() + 1;
    let plan_rel = format!("chats/{chat_id}/plan-{n}.md");
    let brief = providers::plan_brief(video, &plan_rel, &format!("chats/{chat_id}/refs"), message, history, &workspace::skill_index());
    let activity = dir.join("activity.log");
    let before = std::fs::metadata(&activity).map(|m| m.len()).unwrap_or(0) as usize;
    let (result, limited) = run_agent(&app, &id, model.as_deref(), account, &brief, Some(activity.clone())).await;
    if limited {
        return Err(format!("{id} hit its usage limit. Pick another model or Claude account on Create and send the message again."));
    }
    let plan = std::fs::read_to_string(workspace::root().join(&plan_rel)).ok();
    let log = std::fs::read_to_string(&activity).unwrap_or_default();
    let reply = log.get(before..).unwrap_or("").lines().filter_map(|l| l.strip_prefix("agent: ")).last().map(str::to_string);
    match (result, reply) {
        (Err(e), None) if plan.is_none() => Err(e),
        (_, reply) => Ok(json!({
            "reply": reply.unwrap_or_else(|| if plan.is_some() { "The plan is ready.".into() } else { "I could not finish the plan; see the activity log.".into() }),
            "plan": plan,
            "planFile": plan_rel,
        })),
    }
}

/// The app-owned Remotion entry for ranking videos, written fresh before every ranking render.
const RANKING_FILES: &[(&str, &str)] = &[
    ("src/ranking/index.ts", include_str!("../../studio-template/ranking/index.ts")),
    ("src/ranking/Ranking.tsx", include_str!("../../studio-template/ranking/Ranking.tsx")),
];

/// A media file's length in seconds, from ffprobe. Blocking.
fn probe_seconds(file: &str) -> Result<f64, String> {
    let out = std::process::Command::new(tool("ffprobe")?)
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", file])
        .output()
        .map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&out.stdout).trim().parse().map_err(|_| format!("could not read the length of {file}"))
}

/// Downloads one video from a link with yt-dlp into `dir` as `<name>.<ext>`. Returns (path, uploader, seconds). Blocking.
fn ytdlp_download(url: &str, dir: &std::path::Path, name: &str) -> Result<(String, String, f64), String> {
    let ytdlp = workspace::ensure_ytdlp()?;
    let ffmpeg = tool("ffmpeg")?;
    let mut args: Vec<String> = ["--no-playlist", "--no-progress", "-f", "bv*[height<=1920]+ba/b", "--merge-output-format", "mp4"].map(String::from).to_vec();
    // YouTube now needs a JavaScript runtime to unlock its formats; Node is already a studio requirement.
    if proc::which("node").is_some() {
        args.extend(["--js-runtimes".into(), "node".into()]);
    }
    args.extend([
        "--ffmpeg-location".into(),
        ffmpeg,
        "-o".into(),
        dir.join(format!("{name}.%(ext)s")).to_string_lossy().into_owned(),
        "--print".into(),
        "after_move:%(filepath)s|%(uploader)s|%(duration)s".into(),
        url.trim().to_string(),
    ]);
    let out = std::process::Command::new(&ytdlp).args(&args).output().map_err(|e| format!("could not start yt-dlp: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    match stdout.lines().rev().find_map(ranking::parse_download) {
        Some((path, uploader, secs)) if out.status.success() => Ok((path.clone(), uploader, if secs > 0.0 { secs } else { probe_seconds(&path)? })),
        _ => {
            let err = String::from_utf8_lossy(&out.stderr);
            Err(format!("could not download {url}: {}", err.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("yt-dlp failed")))
        }
    }
}

/// Downloads a TikTok, YouTube or other video from its link into the Library.
#[tauri::command]
async fn download_link(app: AppHandle, url: String) -> Result<Generated, String> {
    if !ranking::is_link(&url) {
        return Err("paste a full link starting with https://".into());
    }
    proc::log(&app, format!("downloading {url}..."));
    let name = format!("download-{}", now());
    let (path, uploader, secs) = blocking(move || ytdlp_download(&url, &workspace::renders_dir(), &name)).await?;
    proc::log(&app, format!("downloaded {secs:.0}s{}", if uploader.is_empty() { String::new() } else { format!(" from @{uploader}") }));
    Ok(Generated { path })
}

/// Makes a ranking video: clips from links or files, a Pocket TTS line per rank, rendered by the app's own
/// Remotion composition. No agent runs.
#[tauri::command]
async fn make_ranking(app: AppHandle, req: ranking::RankingRequest) -> Result<Generated, String> {
    ranking::validate(&req)?;
    let root = workspace::root();
    let id = format!("ranking-{}", now());
    let rel_dir = format!("public/ranking/{id}");
    let dir = root.join(&rel_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if proc::which_in(&workspace::pocket_tts_bin(), "pocket-tts").is_none() {
        workspace::install_pocket_tts(&app).await;
    }
    let tts = proc::which_in(&workspace::pocket_tts_bin(), "pocket-tts").ok_or("Pocket TTS is not installed; press Install or Update All in Setup")?;
    let ffmpeg = tool("ffmpeg")?;

    let (intro_line, lines) = ranking::voice_lines(&req);
    let mut clips = vec![];
    for (i, item) in req.items.iter().enumerate() {
        let rank = i + 1;
        let (source, credit, duration) = if ranking::is_link(&item.source) {
            proc::log(&app, format!("#{rank}: downloading {}", item.source.trim()));
            let (url, d) = (item.source.clone(), dir.clone());
            let (path, uploader, secs) = blocking(move || ytdlp_download(&url, &d, &format!("raw-{rank}"))).await?;
            (path, if uploader.is_empty() { String::new() } else { format!("@{uploader}") }, secs)
        } else {
            let path = item.source.trim().to_string();
            if !std::path::Path::new(&path).is_file() {
                return Err(format!("#{rank}: {path} is missing"));
            }
            let p2 = path.clone();
            let secs = blocking(move || probe_seconds(&p2)).await?;
            (path, String::new(), secs)
        };
        let (start, end) = ranking::clip_window(item.start, item.end, duration);
        let clip = dir.join(format!("clip-{rank}.mp4"));
        // Re-encode so every clip plays the same way in Remotion, whatever the site served.
        let args = ["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{start:.3}"), "-to", &format!("{end:.3}"), "-i", &source,
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ar", "48000", "-ac", "2", &clip.to_string_lossy()]
            .map(String::from).to_vec();
        proc::run(&app, &ffmpeg, &args, &root, &[]).await?;
        let voice = dir.join(format!("voice-{rank}.wav"));
        let say = ["generate", "--text", &lines[i], "--voice", &req.voice, "--output-path", &voice.to_string_lossy()].map(String::from).to_vec();
        proc::run(&app, &tts, &say, &root, &[]).await?;
        let v2 = voice.to_string_lossy().into_owned();
        clips.push(ranking::Clip {
            src: format!("{}/clip-{rank}.mp4", rel_dir.trim_start_matches("public/")),
            seconds: end - start,
            label: item.label.trim().to_string(),
            credit,
            voice: format!("{}/voice-{rank}.wav", rel_dir.trim_start_matches("public/")),
            voice_seconds: blocking(move || probe_seconds(&v2)).await?,
        });
    }
    let intro = dir.join("intro.wav");
    let say = ["generate", "--text", &intro_line, "--voice", &req.voice, "--output-path", &intro.to_string_lossy()].map(String::from).to_vec();
    proc::run(&app, &tts, &say, &root, &[]).await?;
    let i2 = intro.to_string_lossy().into_owned();
    let intro_seconds = blocking(move || probe_seconds(&i2)).await?;

    for (rel, body) in RANKING_FILES {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(path, body).map_err(|e| e.to_string())?;
    }
    let props = ranking::props(&req.title, req.vertical, &format!("{}/intro.wav", rel_dir.trim_start_matches("public/")), intro_seconds, &clips);
    let props_path = dir.join("props.json");
    std::fs::write(&props_path, props.to_string()).map_err(|e| e.to_string())?;
    ensure_npm(&app).await?;
    let out_rel = format!("renders/{id}.mp4");
    let args = ["remotion", "render", "src/ranking/index.ts", "Ranking", &out_rel, &format!("--props={}", props_path.to_string_lossy())].map(String::from).to_vec();
    proc::run(&app, &tool("npx")?, &args, &root, &[]).await?;

    // Credit every creator whose clip appears; the description is where YouTube and TikTok viewers look.
    let credits: Vec<String> = clips.iter().filter(|c| !c.credit.is_empty()).map(|c| c.credit.clone()).collect();
    let title: String = format!("Ranking {}", req.title.trim()).chars().take(100).collect();
    let mut description = format!("{title}. Which one is your number 1?");
    if !credits.is_empty() {
        description += &format!("\n\nClips by: {}", credits.join(", "));
    }
    description += "\n\n#ranking #funny #shorts";
    let out = root.join(&out_rel);
    export::write(&out, &export::Meta { title, description, tags: vec!["ranking".into(), "funny".into(), "compilation".into()], privacy: "private".into(), ..Default::default() })?;
    proc::log(&app, format!("ranking saved to {out_rel}"));
    Ok(Generated { path: out.to_string_lossy().into() })
}

/// The app-owned Remotion entry and transcriber for Clips, written fresh before every run.
const CLIP_FILES: &[(&str, &str)] = &[
    ("src/clips/index.ts", include_str!("../../studio-template/clips/index.ts")),
    ("src/clips/Clip.tsx", include_str!("../../studio-template/clips/Clip.tsx")),
    ("scripts-app/transcribe.mjs", include_str!("../../studio-template/clips/transcribe.mjs")),
];

/// Installs Remotion's whisper.cpp helper at the same version as Remotion, saved so later installs keep it.
async fn ensure_whisper(app: &AppHandle) -> Result<(), String> {
    ensure_npm(app).await?;
    let root = workspace::root();
    if root.join("node_modules/@remotion/install-whisper-cpp").exists() {
        return Ok(());
    }
    let pkg = std::fs::read_to_string(root.join("node_modules/remotion/package.json")).map_err(|e| e.to_string())?;
    let version = serde_json::from_str::<Value>(&pkg).ok().and_then(|v| v["version"].as_str().map(str::to_string)).ok_or("could not read the Remotion version")?;
    let args = ["install", "--no-fund", "--no-audit", &format!("@remotion/install-whisper-cpp@{version}")].map(String::from).to_vec();
    proc::run(app, &tool("npm")?, &args, &root, &[]).await
}

/// Clips (from ClipForge): transcribes a long video on this computer, scores every window for hook, energy,
/// pacing and the goal, then renders the best ones as captioned 9:16 shorts with titles and hashtags.
#[tauri::command]
async fn find_clips(app: AppHandle, req: clips::ClipsRequest) -> Result<Value, String> {
    clips::validate(&req)?;
    let root = workspace::root();
    let id = format!("clips-{}", now());
    let rel_dir = format!("public/clips/{id}");
    let dir = root.join(&rel_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ffmpeg = tool("ffmpeg")?;

    let source = if ranking::is_link(&req.source) {
        proc::log(&app, format!("downloading {}", req.source.trim()));
        let (url, d) = (req.source.clone(), dir.clone());
        blocking(move || ytdlp_download(&url, &d, "source")).await?.0
    } else {
        let path = req.source.trim().to_string();
        if !std::path::Path::new(&path).is_file() {
            return Err(format!("{path} is missing"));
        }
        path
    };

    for (rel, body) in CLIP_FILES {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(path, body).map_err(|e| e.to_string())?;
    }
    let wav = dir.join("audio.wav");
    let args = ["-hide_banner", "-loglevel", "error", "-y", "-i", &source, "-vn", "-ar", "16000", "-ac", "1", "-c:a", "pcm_s16le", &wav.to_string_lossy()].map(String::from).to_vec();
    proc::run(&app, &ffmpeg, &args, &root, &[]).await?;
    ensure_whisper(&app).await?;
    if !root.join(".tools/whisper").exists() {
        proc::log(&app, "first run: building whisper.cpp and downloading its model, this takes a few minutes");
    }
    let words_path = dir.join("words.json");
    let args = ["scripts-app/transcribe.mjs".into(), wav.to_string_lossy().into_owned(), words_path.to_string_lossy().into_owned()];
    proc::run(&app, &tool("node")?, &args, &root, &[]).await?;
    let words: Vec<clips::Segment> = serde_json::from_str(&std::fs::read_to_string(&words_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let sentences = clips::sentences(&words);
    let candidates = clips::detect(&sentences, req.min, req.max, &req.goal, 20);
    let (picked, note) = clips::select(&candidates, req.count, &sentences, req.min, req.max);
    if picked.is_empty() {
        return Err(note.unwrap_or_else(|| "no clip scored high enough; try a longer video or another goal".into()));
    }
    proc::log(&app, format!("found {} clips in {} sentences", picked.len(), sentences.len()));

    ensure_npm(&app).await?;
    let mut out = vec![];
    for (i, c) in picked.iter().enumerate() {
        let n = i + 1;
        let cut = dir.join(format!("clip-{n}.mp4"));
        let args = ["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{:.3}", c.start), "-to", &format!("{:.3}", c.end), "-i", &source,
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ar", "48000", "-ac", "2", &cut.to_string_lossy()]
            .map(String::from).to_vec();
        proc::run(&app, &ffmpeg, &args, &root, &[]).await?;
        let props = json!({
            "src": format!("{}/clip-{n}.mp4", rel_dir.trim_start_matches("public/")),
            "seconds": c.end - c.start,
            "vertical": true,
            "framing": req.framing,
            "captions": clips::caption_chunks(&words, c.start, c.end),
        });
        let props_path = dir.join(format!("props-{n}.json"));
        std::fs::write(&props_path, props.to_string()).map_err(|e| e.to_string())?;
        let out_rel = format!("renders/{id}-{n}.mp4");
        let args = ["remotion", "render", "src/clips/index.ts", "Clip", &out_rel, &format!("--props={}", props_path.to_string_lossy())].map(String::from).to_vec();
        proc::run(&app, &tool("npx")?, &args, &root, &[]).await?;
        let video = root.join(&out_rel);
        // Quality check: the render must exist and run the clip's full length.
        let v2 = video.to_string_lossy().into_owned();
        let secs = blocking(move || probe_seconds(&v2)).await?;
        if (secs - (c.end - c.start)).abs() > 1.5 {
            proc::log(&app, format!("clip {n}: rendered {secs:.1}s, expected {:.1}s", c.end - c.start));
        }
        let (title, description, tags) = clips::metadata(c);
        export::write(&video, &export::Meta { title: title.clone(), description, tags, privacy: "private".into(), ..Default::default() })?;
        proc::log(&app, format!("clip {n} saved to {out_rel} (score {})", c.score));
        out.push(json!({ "path": video, "title": title, "score": c.score, "moment": c.moment, "hook": c.hook, "rationale": c.rationale, "start": c.start, "end": c.end }));
    }
    Ok(json!({ "clips": out, "note": note }))
}

#[tauri::command]
async fn clipforge_send(app: AppHandle, video: String, meta: export::Meta) -> Result<String, String> {
    let id = blocking(move || clipforge::send(std::path::Path::new(&video), &meta)).await?;
    proc::log(&app, format!("sent to ClipForge ({id}); it uploads with your connected channel"));
    Ok(id)
}

#[tauri::command]
fn clipforge_result(id: String) -> Result<Option<Value>, String> {
    clipforge::result(&id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    proc::inherit_shell_path();
    if let Err(e) = workspace::ensure() {
        eprintln!("could not create the studio workspace: {e}");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            info,
            agent_models,
            install_skills,
            skills_all,
            installers,
            install_agent,
            signin_agent,
            skill_toggle,
            skill_remove,
            skill_add_github,
            skill_add_folder,
            generate,
            render,
            open_studio,
            list_media,
            edit,
            import_media,
            add_attachment,
            video_meta,
            export_for_youtube,
            render_timeline,
            download_link,
            chat_send,
            make_ranking,
            find_clips,
            jobs_unfinished,
            job_continue,
            job_discard,
            series_list,
            series_create,
            series_episodes,
            clipforge_send,
            clipforge_result
        ])
        .run(tauri::generate_context!())
        .expect("error while running Video Studio");
}

#[cfg(test)]
mod tests {
    #[test]
    fn chat_ids_cannot_leave_the_chats_folder() {
        assert!(super::chat_dir("1765400000-ab12").unwrap().ends_with("chats/1765400000-ab12"));
        for bad in ["", "../x", "a/b", "a b"] {
            assert!(super::chat_dir(bad).is_err(), "{bad}");
        }
    }
}
