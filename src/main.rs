//! voice-maker — AI voice maker CLI like ElevenLabs.
//!
//! Providers:
//!   piper      Free, offline, local TTS (default). Needs `voice-maker setup` once.
//!   sarvam     Sarvam AI Bulbul — Malayalam + Indian languages. Needs SARVAM_API_KEY.
//!   elevenlabs ElevenLabs API. Needs ELEVENLABS_API_KEY.
//!
//! No API keys in code. Keys come from environment variables only.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};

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
        "voice-maker — AI voice maker (like ElevenLabs, in Rust)\n\n\
USAGE:\n  \
voice-maker setup\n  \
voice-maker voices\n  \
voice-maker speak \"text\" -o out.wav [--provider piper|sarvam|elevenlabs] [--voice NAME] [--lang ml-IN] [--speed 1.0]\n\n\
EXAMPLES:\n  \
voice-maker speak \"Hello bro\" -o hello.wav\n  \
voice-maker speak \"Hello bro\" -o hello.mp3\n  \
SARVAM_API_KEY=... voice-maker speak \"നമസ്കാരം\" --provider sarvam --lang ml-IN --voice pooja -o mal.wav\n  \
ELEVENLABS_API_KEY=... voice-maker speak \"Hello\" --provider elevenlabs -o hello.mp3\n\n\
ENV:\n  \
SARVAM_API_KEY       Sarvam AI key (Malayalam / Indian voices)\n  \
ELEVENLABS_API_KEY   ElevenLabs key\n  \
PIPER_BIN            path to piper binary (optional)\n  \
PIPER_MODEL          path to piper .onnx voice model (optional)"
    );
}

fn print_voices() {
    println!("Providers and voices:\n");
    println!("piper (free, offline, default)");
    println!("  en_US-lessac-medium   English (US), female — installed by `voice-maker setup`");
    println!("  More voices: https://github.com/rhasspy/piper/blob/master/VOICES.md");
    println!("  Put any .onnx + .onnx.json in ./models/ and pass --voice <file.onnx>\n");
    println!("sarvam (needs SARVAM_API_KEY) — Malayalam + Indian languages, model bulbul:v3");
    println!("  Languages: ml-IN en-IN hi-IN ta-IN te-IN kn-IN bn-IN gu-IN mr-IN pa-IN od-IN");
    println!("  Speakers:  pooja shubh priya neha kavya ishita ritu roopa (female-leaning)");
    println!("             aditya rahul amit dev ratan varun kabir rohan (male-leaning)");
    println!("  Malayalam tip: --lang ml-IN --voice pooja  (or shubh)\n");
    println!("elevenlabs (needs ELEVENLABS_API_KEY)");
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
    let mut provider = "piper".to_string();
    let mut voice: Option<String> = None;
    let mut lang = "ml-IN".to_string();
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
            "--lang" | "--language" => lang = next("--lang")?,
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
    Ok(Opts { text, out, provider, voice, lang, speed })
}

fn cmd_speak(args: &[String]) -> Result<(), String> {
    let o = parse_speak(args)?;
    if let Some(parent) = o.out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create output dir: {e}"))?;
        }
    }
    match o.provider.as_str() {
        "piper" | "local" => speak_piper(&o),
        "sarvam" => speak_sarvam(&o),
        "elevenlabs" | "eleven" => speak_elevenlabs(&o),
        other => Err(format!(
            "unknown provider '{other}'. Use piper, sarvam, or elevenlabs"
        )),
    }?;
    let size = fs::metadata(&o.out).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        return Err(format!("output file {} is empty", o.out.display()));
    }
    println!("Saved {} ({} bytes, provider: {})", o.out.display(), size, o.provider);
    Ok(())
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

fn speak_sarvam(o: &Opts) -> Result<(), String> {
    let key = env::var("SARVAM_API_KEY").map_err(|_| {
        "SARVAM_API_KEY is not set. Get a key at dashboard.sarvam.ai, then:\n  \
         export SARVAM_API_KEY=your_key\n  \
         voice-maker speak \"നമസ്കാരം\" --provider sarvam --lang ml-IN -o mal.wav"
            .to_string()
    })?;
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
    let resp = curl_post(
        "https://api.sarvam.ai/text-to-speech",
        &[("api-subscription-key", &key), ("Content-Type", "application/json")],
        &body,
    )?;
    let text = String::from_utf8_lossy(&resp);
    let b64 = extract_first_json_string(&text, "audios").ok_or_else(|| {
        format!("Sarvam API error / unexpected response: {}", truncate(&text, 400))
    })?;
    let wav = base64_decode(&b64).ok_or("Sarvam returned invalid base64 audio")?;
    write_audio(&wav, &o.out, "wav")
}

// ---------- ElevenLabs ----------

fn speak_elevenlabs(o: &Opts) -> Result<(), String> {
    let key = env::var("ELEVENLABS_API_KEY").map_err(|_| {
        "ELEVENLABS_API_KEY is not set. Get a key at elevenlabs.io, then:\n  \
         export ELEVENLABS_API_KEY=your_key\n  \
         voice-maker speak \"Hello\" --provider elevenlabs -o hello.mp3"
            .to_string()
    })?;
    let voice_id = o
        .voice
        .clone()
        .unwrap_or_else(|| "JBFqnCBsd6RMkjVDRZzb".to_string());
    let url = format!("https://api.elevenlabs.io/v1/text-to-speech/{voice_id}");
    let body = format!(
        "{{\"text\":{},\"model_id\":\"eleven_multilingual_v2\"}}",
        json_str(&o.text)
    );
    let resp = curl_post(
        &url,
        &[("xi-api-key", &key), ("Content-Type", "application/json")],
        &body,
    )?;
    // ElevenLabs returns raw mp3 bytes on success, JSON on error.
    if resp.starts_with(b"{") {
        return Err(format!(
            "ElevenLabs API error: {}",
            truncate(&String::from_utf8_lossy(&resp), 400)
        ));
    }
    write_audio(&resp, &o.out, "mp3")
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

fn curl_post(url: &str, headers: &[(&str, &str)], body: &str) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--fail-with-body", "-X", "POST", url]);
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
    if output.stdout.is_empty() && !output.status.success() {
        return Err(format!(
            "request failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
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
