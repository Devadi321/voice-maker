# voice-maker 🎙️

AI voice maker CLI like ElevenLabs, written in Rust. Type text, get a voice file.

Three providers:

| Provider | Cost | Languages | Needs |
|---|---|---|---|
| **piper** (default) | Free, offline | English + many Piper voices | one-time `setup` download |
| **sarvam** | API credits | **Malayalam** + Indian languages | `SARVAM_API_KEY` |
| **elevenlabs** | API credits | Many, very natural | `ELEVENLABS_API_KEY` |

No API keys in code. Keys come from environment variables only.

## Install

```bash
git clone https://github.com/Devadi321/voice-maker
cd voice-maker
cargo build --release
./target/release/voice-maker setup   # downloads Piper + English voice (~90 MB total)
```

`setup` puts the Piper engine in `./tools/` and the voice model in `./models/`
(both gitignored). Needs `curl` and `tar`. MP3 output also needs `ffmpeg`.

## Usage

```bash
# Free local voice (English)
voice-maker speak "Hello bro, this is your Rust voice maker." -o hello.wav
voice-maker speak "Hello bro" -o hello.mp3
voice-maker speak "Slow down" -o slow.wav --speed 0.8

# List providers and voices
voice-maker voices

# Malayalam / Indian voices via Sarvam AI (Bulbul)
export SARVAM_API_KEY=your_key        # from dashboard.sarvam.ai
voice-maker speak "നമസ്കാരം, സുഖമാണോ?" --provider sarvam --lang ml-IN --voice pooja -o mal.wav
voice-maker speak "नमस्ते" --provider sarvam --lang hi-IN --voice shubh -o hindi.wav

# ElevenLabs
export ELEVENLABS_API_KEY=your_key    # from elevenlabs.io
voice-maker speak "Hello, this is ElevenLabs." --provider elevenlabs -o hello.mp3
voice-maker speak "Hello" --provider elevenlabs --voice <voice_id> -o hello.mp3
```

## Voices

- **Piper:** default `en_US-lessac-medium` (English US female). More voices at
  https://github.com/rhasspy/piper/blob/master/VOICES.md — download any
  `.onnx` + `.onnx.json` into `./models/` and pass `--voice <file.onnx>`.
  Piper has no good Malayalam voice; use Sarvam for Malayalam.
- **Sarvam (bulbul:v3):** languages `ml-IN en-IN hi-IN ta-IN te-IN kn-IN bn-IN
  gu-IN mr-IN pa-IN od-IN`. Speakers include `pooja shubh priya neha kavya
  ishita aditya rahul amit dev ratan varun`. For Malayalam try `--voice pooja`
  or `--voice shubh`.
- **ElevenLabs:** `--voice` is a voice ID from your ElevenLabs dashboard.
  Default is George (`JBFqnCBsd6RMkjVDRZzb`).

## Environment variables

| Variable | Use |
|---|---|
| `SARVAM_API_KEY` | Sarvam provider key |
| `ELEVENLABS_API_KEY` | ElevenLabs provider key |
| `PIPER_BIN` | custom path to piper binary |
| `PIPER_MODEL` | custom path to piper `.onnx` model |

## How it works

- Piper runs fully offline on your machine — free forever, no key, no internet
  after setup.
- Sarvam and ElevenLabs are called over HTTPS with `curl` under the hood;
  the returned audio is saved (and converted with `ffmpeg` if you ask for a
  different extension than the provider returns).

## License

MIT. Piper and its voices have their own licenses (see rhasspy/piper).
