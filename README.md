# voice-maker 🎙️ v2 — free-provider aggregator

AI voice maker CLI like ElevenLabs, written in Rust. Type text, get a voice file.

**v2 idea: take everything free, and if one finishes, find another alternative.**
Default provider is `auto`: it tries free-credit providers in order, rotates
multiple keys, skips exhausted ones, and always falls back to Piper local
unlimited offline TTS — so it always makes audio.

| Order | Malayalam / Indian | English |
|---|---|---|
| 1 | **sarvam** (free credits) | **elevenlabs** (free credits) |
| 2 | **elevenlabs** | **sarvam** |
| 3 | **piper** local unlimited (English voice, warning shown) | **piper** local unlimited |

## Free credits table

| Provider | Free offer | Signup | Env var |
|---|---|---|---|
| **Sarvam AI** | ₹100 free credits on signup, Malayalam included | https://www.sarvam.ai/try/tts-api (dashboard.sarvam.ai) | `SARVAM_API_KEYS` |
| **ElevenLabs** | 10,000 credits/month free plan (~10 min voice, non-commercial) | https://elevenlabs.io | `ELEVENLABS_API_KEYS` |
| **Gnani AI** | 500 free TTS minutes claimed, Malayalam voices — manual source, not integrated yet (no verified API key flow tested) | https://www.gnani.ai/text-to-speech/malayalam | — |
| **Piper** | Unlimited, offline, forever | `voice-maker setup` | — |

Manual free sources (not integrated — no captcha bypass, no fake accounts,
no scraping against terms): Gnani above, and Microsoft Edge read-aloud /
`edge-tts` on your own machine (blocked from some networks; Malayalam voice
`ml-IN-SobhanaNeural` exists there). If a provider gives you an API key,
add it as an env var below and `auto` will use it.

## Install

```bash
git clone https://github.com/Devadi321/voice-maker
cd voice-maker
cargo build --release
./target/release/voice-maker setup   # downloads Piper + English voice (~90 MB)
```

## Usage

```bash
# Auto (default): free providers first, Piper last. Always makes audio.
voice-maker speak "Hello bro, auto mode finds a free voice." -o hello.wav
voice-maker speak "നമസ്കാരം, സുഖമാണോ?" --lang ml-IN -o mal.wav
# Malayalam script is auto-detected even without --lang.

# See provider order, key counts, exhausted status (never prints keys)
voice-maker providers

# Clear exhausted-key memory (auto-resets after 30 days anyway)
voice-maker reset

# Force one provider
voice-maker speak "Hello" --provider piper -o hello.mp3
voice-maker speak "നമസ്കാരം" --provider sarvam --lang ml-IN --voice pooja -o mal.wav

voice-maker voices
```

## Adding keys (multiple keys rotate automatically)

```bash
export SARVAM_API_KEYS=key1,key2,key3
export ELEVENLABS_API_KEYS=key1,key2
# Single-key vars still work:
export SARVAM_API_KEY=key1
export ELEVENLABS_API_KEY=key1
```

No keys in code, ever. Keys are never printed — logs show only provider and
key number (`sarvam key #2: exhausted, trying next`).

## How fallback works

1. `auto` picks the order by language (table above).
2. For each provider it tries every key in order, skipping keys marked
   exhausted.
3. HTTP 402/429 or quota/credit/rate-limit errors mark that key exhausted in
   `.voice-maker-state.json` (gitignored, contains no secrets — only
   `provider:index` and a day number). Marks auto-expire after 30 days, or
   clear them anytime with `voice-maker reset`.
4. Other failures (bad key, network, timeout — 45s max per call) move to the
   next key/provider.
5. Piper local runs last, unlimited and offline, so a file is always made.
   For Malayalam text Piper uses its English voice and prints a warning —
   add a Sarvam key for real Malayalam.

## Voices

- **Piper:** default `en_US-lessac-medium`. More voices at
  https://github.com/rhasspy/piper/blob/master/VOICES.md — put any
  `.onnx` + `.onnx.json` in `./models/` and pass `--voice <file.onnx>`.
- **Sarvam (bulbul:v3):** languages `ml-IN en-IN hi-IN ta-IN te-IN kn-IN
  bn-IN gu-IN mr-IN pa-IN od-IN`; speakers include `pooja shubh priya
  aditya rahul`. Malayalam: `--voice pooja` or `--voice shubh`.
- **ElevenLabs:** `--voice` is a voice ID from your dashboard
  (default George). Speaker names like `pooja` are ignored there.

## Environment variables

| Variable | Use |
|---|---|
| `SARVAM_API_KEYS` / `SARVAM_API_KEY` | Sarvam key(s), comma-separated |
| `ELEVENLABS_API_KEYS` / `ELEVENLABS_API_KEY` | ElevenLabs key(s) |
| `PIPER_BIN` / `PIPER_MODEL` | optional Piper paths |

Needs `curl` for API providers, `ffmpeg` for MP3 conversion.

## License

MIT. Piper and its voices have their own licenses (see rhasspy/piper).
Use free credits within each provider's terms (e.g. ElevenLabs free plan is
non-commercial).
