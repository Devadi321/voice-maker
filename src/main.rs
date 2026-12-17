//! voice-maker — AI voice maker CLI like ElevenLabs.
//!
//! Providers (v2 free-provider aggregator):
//!   auto       Default. Tries free-credit providers in order, rotates keys,
//!              skips exhausted ones, and always falls back to Piper local
//!              unlimited offline TTS so audio is always made.
//!   sarvam     Sarvam AI Bulbul — Malayalam + Indian languages.
//!   elevenlabs ElevenLabs API.
//!   piper      Free, offline, local TTS. Needs `voice-maker setup` once.
//!
//! No API keys in code. Keys come from environment variables only.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const PIPER_URL: &str =
    "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz";
const MODEL_URL: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0/en/en_US/lessac/medium/en_US-lessac-medium.onnx";
const MODEL_JSON_URL: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0/en/en_US/lessac/medium/en_US-lessac-medium.onnx.json";
const DEFAULT_MODEL: &str = "en_US-lessac-medium.onnx";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    let rest = if args.len() > 1 { &args[1..] } else { &[] };
    let result = match cmd {
        "speak" => cmd_speak(rest),
        "voices" | "list-voices" => {
            print_voices();
            Ok(())
        }
        "providers" => {
            print_providers();
            Ok(())
        }
        "reset" => cmd_reset(),
        "setup" => cmd_setup(),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        other => Err(format!("unknown command '{other}'. Run: voice-maker help")),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        exit(1);
    }
}

fn print_help() {
    println!(
        "voice-maker v2 — free-provider voice aggregator (Rust)

\
USAGE:
  \
voice-maker setup
  \
voice-maker providers
  \
voice-maker voices
  \
voice-maker reset
  \
voice-maker speak \"text\" -o out.wav [--provider auto|sarvam|elevenlabs|piper] [--voice NAME] [--lang ml-IN] [--speed 1.0]

\
AUTO (default): tries free-credit providers in order, rotates multiple keys,
\
skips exhausted keys (remembered 30 days in .voice-maker-state.json), and
\
always falls back to Piper local unlimited offline TTS.
\
Malayalam order: sarvam -> elevenlabs -> piper (English voice, warning).
\
English order:   elevenlabs -> sarvam -> piper.

\
EXAMPLES:
  \
voice-maker speak \"Hello bro\" -o hello.wav
  \
voice-maker speak \"നമസ്കാരം\" --lang ml-IN -o mal.wav
  \
voice-maker speak \"Hello\" --provider piper -o hello.mp3

\
ENV (comma-separated for multiple keys; single-key vars still work):
  \
SARVAM_API_KEYS / SARVAM_API_KEY           Sarvam keys (Malayalam / Indian)
  \
ELEVENLABS_API_KEYS / ELEVENLABS_API_KEY   ElevenLabs keys
  \
PIPER_BIN / PIPER_MODEL                    optional Piper paths"
    );
}

fn print_voices() {
    println!("Providers and voices:\n");
    println!("auto (default): sarvam/elevenlabs free credits first, piper local last — always makes audio\n");
    println!("piper (free, offline, unlimited fallback)");
    println!("  en_US-lessac-medium   English (US), female — installed by `voice-maker setup`");
    println!("  More voices: https://github.com/rhasspy/piper/blob/master/VOICES.md");
    println!("  Put any .onnx + .onnx.json in ./models/ and pass --voice <file.onnx>\n");
    println!("sarvam (SARVAM_API_KEYS or SARVAM_API_KEY) — Malayalam + Indian languages, model bulbul:v3");
    println!("  Languages: ml-IN en-IN hi-IN ta-IN te-IN kn-IN bn-IN gu-IN mr-IN pa-IN od-IN");
    println!("  Speakers:  pooja shubh priya neha kavya ishita ritu roopa (female-leaning)");
    println!("             aditya rahul amit dev ratan varun kabir rohan (male-leaning)");
    println!("  Malayalam tip: --lang ml-IN --voice pooja  (or shubh)\n");
    println!("elevenlabs (ELEVENLABS_API_KEYS or ELEVENLABS_API_KEY)");
    println!("  --voice <voice_id>   default JBFqnCBsd6RMkjVDRZzb (George)");
    println!("  Find voice IDs in your ElevenLabs dashboard / API /v1/voices");
}

struct Opts {
    text: String,
    out: PathBuf,
    provider: String,
    voice: Option<String>,
    lang: String,
    speed: f64,
}

fn parse_speak(args: &[String]) -> Result<Opts, String> {
    let mut text_parts: Vec<String> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut provider = "auto".to_string();
    let mut voice: Option<String> = None;
    let mut lang = "en-IN".to_string();
    let mut lang_set = false;
    let mut speed = 1.0f64;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let mut next = |name: &str| -> Result<String, String> {
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match a.as_str() {
            "-o" | "--out" | "--output" => out = Some(PathBuf::from(next("-o")?)),
            "--provider" | "-p" => provider = next("--provider")?.to_lowercase(),
            "--voice" | "-v" => voice = Some(next("--voice")?),
            "--lang" | "--language" => { lang = next("--lang")?; lang_set = true; }
            "--speed" => {
                speed = next("--speed")?
                    .parse()
                    .map_err(|_| "--speed must be a number like 1.0".to_string())?
            }
            "-h" | "--help" => {
                print_help();
                exit(0);
            }
            _ if a.starts_with('-') => return Err(format!("unknown flag '{a}'")),
            _ => text_parts.push(a.clone()),
        }
        i += 1;
    }
    let text = text_parts.join(" ").trim().to_string();
    if text.is_empty() {
        return Err("no text given. Example: voice-maker speak \"Hello bro\" -o hello.wav".into());
    }
    let out = out.unwrap_or_else(|| PathBuf::from("out.wav"));
    if !lang_set && text.chars().any(|c| ('\u{0D00}'..='\u{0D7F}').contains(&c)) {
        lang = "ml-IN".to_string();
    }
    Ok(Opts { text, out, provider, voice, lang, speed })
}

enum Attempt {
    Done,
    Exhausted(String),
    Failed(String),
}

fn provider_order(lang: &str) -> Vec<&'static str> {
    if lang.to_lowercase().starts_with("en") {
        vec!["elevenlabs", "sarvam", "piper"]
    } else {
        // Malayalam and other Indian languages: Sarvam first.
        vec!["sarvam", "elevenlabs", "piper"]
    }
}

fn keys_for(provider: &str) -> Vec<String> {
    let (plural, single) = match provider {
        "sarvam" => ("SARVAM_API_KEYS", "SARVAM_API_KEY"),
        _ => ("ELEVENLABS_API_KEYS", "ELEVENLABS_API_KEY"),
    };
    let mut keys: Vec<String> = Vec::new();
    if let Ok(v) = env::var(plural) {
        for k in v.split(',') {
            let k = k.trim();
            if !k.is_empty() && !keys.iter().any(|x| x == k) {
                keys.push(k.to_string());
            }
        }
    }
    if let Ok(v) = env::var(single) {
        let v = v.trim();
        if !v.is_empty() && !keys.iter().any(|x| x == v) {
            keys.push(v.to_string());
        }
    }
    keys
}

fn try_api_provider(o: &Opts, provider: &str) -> Attempt {
    let keys = keys_for(provider);
    if keys.is_empty() {
        return Attempt::Failed(format!("{provider}: no API key set, skipping"));
    }
    let mut last = String::new();
    for (i, key) in keys.iter().enumerate() {
        if is_exhausted(provider, i) {
            println!("{provider} key #{}: marked exhausted, skipping", i + 1);
            continue;
        }
        let r = match provider {
            "sarvam" => speak_sarvam(o, key),
            _ => speak_elevenlabs(o, key),
        };
        match r {
            Attempt::Done => {
                println!("{provider} key #{}: success", i + 1);
                return Attempt::Done;
            }
            Attempt::Exhausted(msg) => {
                println!("{provider} key #{}: exhausted ({msg}), trying next", i + 1);
                mark_exhausted(provider, i);
                last = msg;
            }
            Attempt::Failed(msg) => {
                println!("{provider} key #{}: failed ({msg}), trying next", i + 1);
                last = msg;
            }
        }
    }
    if last.is_empty() {
        Attempt::Exhausted(format!("{provider}: all keys exhausted"))
    } else {
        Attempt::Failed(format!("{provider}: {last}"))
    }
}

fn cmd_speak(args: &[String]) -> Result<(), String> {
    let o = parse_speak(args)?;
    if let Some(parent) = o.out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create output dir: {e}"))?;
        }
    }
    let used: String = match o.provider.as_str() {
        "piper" | "local" => {
            speak_piper(&o)?;
            "piper".into()
        }
        "sarvam" | "elevenlabs" | "eleven" => {
            let p = if o.provider == "eleven" { "elevenlabs" } else { o.provider.as_str() };
            match try_api_provider(&o, p) {
                Attempt::Done => p.into(),
                Attempt::Exhausted(m) | Attempt::Failed(m) => return Err(m),
            }
        }
        "auto" => {
            let mut used = String::new();
            for p in provider_order(&o.lang) {
                if p == "piper" {
                    if !o.lang.to_lowercase().starts_with("en") {
                        eprintln!("warning: free providers unavailable/exhausted; Piper fallback uses an English voice for {} text", o.lang);
                    }
                    println!("piper (local, unlimited): making audio");
                    speak_piper(&o)?;
                    used = "piper".into();
                    break;
                }
                match try_api_provider(&o, p) {
                    Attempt::Done => {
                        used = p.into();
                        break;
                    }
                    Attempt::Exhausted(m) | Attempt::Failed(m) => println!("{m}; trying alternative"),
                }
            }
            used
        }
        other => return Err(format!("unknown provider '{other}'. Use auto, sarvam, elevenlabs, or piper")),
    };
    let size = fs::metadata(&o.out).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        return Err(format!("output file {} is empty", o.out.display()));
    }
    println!("Saved {} ({} bytes, provider: {})", o.out.display(), size, used);
    Ok(())
}

fn print_providers() {
    println!("Auto order (Malayalam/Indian): sarvam -> elevenlabs -> piper (local unlimited)");
    println!("Auto order (English):          elevenlabs -> sarvam -> piper (local unlimited)
");
    for p in ["sarvam", "elevenlabs"] {
        let keys = keys_for(p);
        let exhausted: Vec<String> = (0..keys.len())
            .filter(|i| is_exhausted(p, *i))
            .map(|i| format!("#{}", i + 1))
            .collect();
        println!(
            "{p}: {} key(s) set{}",
            keys.len(),
            if exhausted.is_empty() {
                String::new()
            } else {
                format!(", exhausted: {}", exhausted.join(", "))
            }
        );
    }
    let piper_ok = find_file("PIPER_BIN", "tools/piper/piper", Some("piper")).is_some();
    println!("piper: local unlimited fallback ({})", if piper_ok { "installed" } else { "run: voice-maker setup" });
    println!("
Exhausted keys are remembered 30 days in .voice-maker-state.json. Clear with: voice-maker reset");
}

fn cmd_reset() -> Result<(), String> {
    let path = state_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    println!("Exhausted-key state cleared. All keys will be tried again.");
    Ok(())
}

// ---------- exhausted-key state (gitignored, no secrets) ----------

fn state_path() -> PathBuf {
    PathBuf::from(".voice-maker-state.json")
}

fn today_days() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86400) as i64)
        .unwrap_or(0)
}

/// State format: {"exhausted":{"sarvam:0":20600}} — provider:key-index -> day.
fn load_state() -> Vec<(String, i64)> {
    let text = fs::read_to_string(state_path()).unwrap_or_default();
    let mut out = Vec::new();
    let today = today_days();
    for part in text.split('"') {
        if let Some((prov, idx)) = part.split_once(':') {
            if (prov == "sarvam" || prov == "elevenlabs") && idx.parse::<usize>().is_ok() {
                // day number follows after the closing quote and colon
                if let Some(pos) = text.find(&format!("\"{part}\"")) {
                    let rest = &text[pos + part.len() + 2..];
                    let num: String = rest.chars().skip_while(|c| !c.is_ascii_digit() && *c != '-')
                        .take_while(|c| c.is_ascii_digit() || *c == '-').collect();
                    if let Ok(day) = num.parse::<i64>() {
                        if today - day < 30 {
                            out.push((part.to_string(), day));
                        }
                    }
                }
            }
        }
    }
    out
}

fn save_state(entries: &[(String, i64)]) {
    let body: Vec<String> = entries.iter().map(|(k, d)| format!("\"{k}\":{d}")).collect();
    let _ = fs::write(state_path(), format!("{{\"exhausted\":{{{}}}}}", body.join(",")));
}

fn is_exhausted(provider: &str, idx: usize) -> bool {
    load_state().iter().any(|(k, _)| k == &format!("{provider}:{idx}"))
}

fn mark_exhausted(provider: &str, idx: usize) {
    let mut entries = load_state();
    let key = format!("{provider}:{idx}");
    entries.retain(|(k, _)| k != &key);
    entries.push((key, today_days()));
    save_state(&entries);
}

fn classify(status: u32, body: &[u8]) -> Option<Attempt> {
    let text = String::from_utf8_lossy(body).to_lowercase();
    let quota = status == 402 || status == 429
        || ["quota", "credit", "insufficient", "rate limit", "rate_limit", "exhausted", "limit exceeded"]
            .iter().any(|w| text.contains(w));
    if quota {
        Some(Attempt::Exhausted(format!("HTTP {status} quota/rate limit")))
    } else if status >= 400 {
        Some(Attempt::Failed(format!("HTTP {status}: {}", truncate(&String::from_utf8_lossy(body), 200))))
    } else {
        None
    }
}

// ---------- Piper (free, offline) ----------

fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Look in: env var, ./<rel>, exe_dir/<rel>, exe_dir/../../<rel> (target/release), PATH name.
fn find_file(env_key: &str, rel: &str, path_name: Option<&str>) -> Option<PathBuf> {
    if let Ok(v) = env::var(env_key) {
        let p = PathBuf::from(v);
        if p.exists() {
            return Some(p);
        }
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let exe = exe_dir();
    let candidates = [
        cwd.join(rel),
        exe.join(rel),
        exe.join("../..").join(rel),
        exe.join("../../..").join(rel),
    ];
    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    path_name.map(PathBuf::from)
}

fn speak_piper(o: &Opts) -> Result<(), String> {
    let piper = find_file("PIPER_BIN", "tools/piper/piper", Some("piper"))
        .ok_or("piper binary not found. Run: voice-maker setup")?;
    let model_rel = match &o.voice {
        Some(v) if v.ends_with(".onnx") => {
            if Path::new(v).exists() {
                v.clone()
            } else {
                format!("models/{v}")
            }
        }
        _ => format!("models/{DEFAULT_MODEL}"),
    };
    let model = find_file("PIPER_MODEL", &model_rel, None).ok_or_else(|| {
        format!("voice model not found ({model_rel}). Run: voice-maker setup")
    })?;

    let want_mp3 = o.out.extension().map(|e| e == "mp3").unwrap_or(false);
    let wav_out = if want_mp3 {
        env::temp_dir().join(format!("voice-maker-{}.wav", std::process::id()))
    } else {
        o.out.clone()
    };
    let length_scale = if o.speed > 0.0 { 1.0 / o.speed } else { 1.0 };
    let mut child = Command::new(&piper)
        .arg("--model")
        .arg(&model)
        .arg("--output_file")
        .arg(&wav_out)
        .arg("--length_scale")
        .arg(format!("{length_scale:.3}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "cannot run piper ({}): {e}. Run: voice-maker setup",
                piper.display()
            )
        })?;
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(o.text.as_bytes())
        .map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "piper failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    if want_mp3 {
        convert_with_ffmpeg(&wav_out, &o.out)?;
        let _ = fs::remove_file(&wav_out);
    }
    Ok(())
}

fn cmd_setup() -> Result<(), String> {
    // Downloads Piper + one English voice into ./tools and ./models (gitignored).
    run("mkdir", &["-p", "tools", "models"])?;
    if !Path::new("tools/piper/piper").exists() {
        println!("Downloading Piper (free local TTS engine)...");
        run("curl", &["-L", "--fail", "-o", "/tmp/piper.tar.gz", PIPER_URL])?;
        run("tar", &["xzf", "/tmp/piper.tar.gz", "-C", "tools"])?;
    }
    let model = format!("models/{DEFAULT_MODEL}");
    if !Path::new(&model).exists() {
        println!("Downloading English voice en_US-lessac-medium (~61 MB)...");
        run("curl", &["-L", "--fail", "-o", &model, MODEL_URL])?;
        run(
            "curl",
            &["-L", "--fail", "-o", &format!("{model}.json"), MODEL_JSON_URL],
        )?;
    }
    println!("Setup done. Try: voice-maker speak \"Hello bro\" -o hello.wav");
    Ok(())
}

// ---------- Sarvam (Malayalam / Indian) ----------

fn speak_sarvam(o: &Opts, key: &str) -> Attempt {
    let speaker = o.voice.clone().unwrap_or_else(|| "pooja".to_string());
    // bulbul:v3 request. language_code is the current field; target_language_code
    // is included too for older API versions that still expect it.
    let body = format!(
        "{{\"text\":{},\"language_code\":{},\"target_language_code\":{},\"speaker\":{},\"model\":\"bulbul:v3\",\"pace\":{}}}",
        json_str(&o.text),
        json_str(&o.lang),
        json_str(&o.lang),
        json_str(&speaker),
        o.speed
    );
    let (status, resp) = match curl_post_status(
        "https://api.sarvam.ai/text-to-speech",
        &[("api-subscription-key", key), ("Content-Type", "application/json")],
        &body,
    ) {
        Ok(v) => v,
        Err(e) => return Attempt::Failed(e),
    };
    if let Some(a) = classify(status, &resp) {
        return a;
    }
    let text = String::from_utf8_lossy(&resp);
    let b64 = match extract_first_json_string(&text, "audios") {
        Some(v) => v,
        None => return Attempt::Failed(format!("Sarvam unexpected response: {}", truncate(&text, 300))),
    };
    let wav = match base64_decode(&b64) {
        Some(v) => v,
        None => return Attempt::Failed("Sarvam returned invalid base64 audio".into()),
    };
    match write_audio(&wav, &o.out, "wav") {
        Ok(()) => Attempt::Done,
        Err(e) => Attempt::Failed(e),
    }
}

// ---------- ElevenLabs ----------

fn speak_elevenlabs(o: &Opts, key: &str) -> Attempt {
    let voice_id = match &o.voice {
        Some(v) if v.len() >= 15 && v.chars().all(|c| c.is_ascii_alphanumeric()) => v.clone(),
        _ => "JBFqnCBsd6RMkjVDRZzb".to_string(),
    };
    let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{voice_id}");
    let body = format!(
        "{{\"text\":{},\"model_id\":\"eleven_multilingual_v2\"}}",
        json_str(&o.text)
    );
    let (status, resp) = match curl_post_status(
        &url,
        &[("xi-api-key", key), ("Content-Type", "application/json")],
        &body,
    ) {
        Ok(v) => v,
        Err(e) => return Attempt::Failed(e),
    };
    if let Some(a) = classify(status, &resp) {
        return a;
    }
    if resp.starts_with(b"{") {
        return Attempt::Failed(format!(
            "ElevenLabs API error: {}",
            truncate(&String::from_utf8_lossy(&resp), 300)
        ));
    }
    match write_audio(&resp, &o.out, "mp3") {
        Ok(()) => Attempt::Done,
        Err(e) => Attempt::Failed(e),
    }
}

// ---------- helpers ----------

/// Write audio bytes; convert with ffmpeg if the extension does not match.
fn write_audio(bytes: &[u8], out: &Path, native_ext: &str) -> Result<(), String> {
    let want = out
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if want.is_empty() || want == native_ext {
        fs::write(out, bytes).map_err(|e| format!("cannot write {}: {e}", out.display()))
    } else {
        let tmp = env::temp_dir().join(format!("voice-maker-{}.{native_ext}", std::process::id()));
        fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        let r = convert_with_ffmpeg(&tmp, out);
        let _ = fs::remove_file(&tmp);
        r
    }
}

fn convert_with_ffmpeg(input: &Path, out: &Path) -> Result<(), String> {
    let status = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-i"])
        .arg(input)
        .arg(out)
        .status()
        .map_err(|e| format!("ffmpeg needed to convert to {} but not found: {e}. Save as .wav instead.", out.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg conversion to {} failed", out.display()))
    }
}

fn curl_post_status(url: &str, headers: &[(&str, &str)], body: &str) -> Result<(u32, Vec<u8>), String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--connect-timeout", "10", "--max-time", "45", "-w", "\n__VM_STATUS__%{http_code}", "-X", "POST", url]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    let mut child = cmd
        .arg("--data-binary")
        .arg("@-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl not found (needed for API providers): {e}"))?;
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(body.as_bytes())
        .map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let raw = output.stdout;
    let marker = b"\n__VM_STATUS__";
    if let Some(pos) = raw.windows(marker.len()).rposition(|w| w == marker) {
        let status: u32 = String::from_utf8_lossy(&raw[pos + marker.len()..])
            .trim().parse().unwrap_or(0);
        return Ok((status, raw[..pos].to_vec()));
    }
    if raw.is_empty() && !output.status.success() {
        return Err(format!(
            "request failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok((200, raw))
}

fn run(prog: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(prog)
        .args(args)
        .status()
        .map_err(|e| format!("cannot run {prog}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{prog} {} failed", args.join(" ")))
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Find `"key": ["<value>", ...]` or `"key": "<value>"` and return the value.
fn extract_first_json_string(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let start = json.find(&pat)? + pat.len();
    let rest = &json[start..];
    let quote = rest.find('"')?;
    let value_start = quote + 1;
    let mut value = String::new();
    let mut chars = rest[value_start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(value),
            '\\' => {
                if let Some(n) = chars.next() {
                    value.push(n);
                }
            }
            _ => value.push(c),
        }
    }
    None
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut n: u32 = 0;
        let mut pad = 0;
        for i in 0..4 {
            n <<= 6;
            if i < chunk.len() && chunk[i] != b'=' {
                n |= val(chunk[i])?;
            } else {
                pad += 1;
            }
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}...", s.chars().take(max).collect::<String>())
    }
}
