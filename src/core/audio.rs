//! Audio output devices and sound playback.
//!
//! No audio crate and no FFI: the session tools do the work. Devices come from
//! PipeWire (`pw-dump`), then PulseAudio (`pactl`), then WirePlumber (`wpctl`);
//! playback from `pw-play`, `paplay` or, with nothing better around, `aplay`.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::core::config::expand_home;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sink {
    pub id: String,
    pub label: String,
}

/// Output devices the session knows about, default first.
pub fn sinks() -> Vec<Sink> {
    first_sinks(&[
        ("pw-dump", &[], parse_pw_dump),
        ("pactl", &["list", "short", "sinks"], parse_pactl),
        ("wpctl", &["status"], parse_wpctl_status),
    ])
}

/// Play `file`, optionally on `sink` (one of [`sinks`] ids) at `volume` (0-100).
pub fn play(file: &str, volume: Option<u8>, sink: Option<&str>) -> Result<(), String> {
    let path = expand_home(file);
    if !Path::new(&path).is_file() {
        return Err(format!("file audio inesistente: {path}"));
    }
    let sink = sink.filter(|sink| !sink.trim().is_empty());
    let mut tried = Vec::new();
    for (program, args) in player_commands(&path, volume, sink) {
        tried.push(program);
        if spawn_detached(program, &args).is_ok() {
            return Ok(());
        }
    }
    Err(format!(
        "nessun lettore audio disponibile per {path} (provato: {})",
        tried.join(", ")
    ))
}

// ---------------------------------------------------------------- devices ---

/// Program, arguments and output parser of one device listing tool.
type SinkSource = (&'static str, &'static [&'static str], fn(&str) -> Vec<Sink>);

/// First tool that answers with at least one device wins.
fn first_sinks(candidates: &[SinkSource]) -> Vec<Sink> {
    for (program, args, parse) in candidates {
        if let Some(output) = tool_output(program, args) {
            let found = parse(&output);
            if !found.is_empty() {
                return found;
            }
        }
    }
    Vec::new()
}

fn tool_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// PipeWire: nodes whose `media.class` is `Audio/Sink`. The id is
/// `object.serial` (accepted by `pw-play --target`), the index as fallback.
fn parse_pw_dump(dump: &str) -> Vec<Sink> {
    let default = dump.find("\"default.audio.sink\"").and_then(|at| {
        let rest = &dump[at..];
        let rest = &rest[rest.find("\"name\"")?..];
        json_text(rest, "\"name\"").map(str::to_string)
    });
    let mut found: Vec<(String, Sink)> = json_objects(dump)
        .into_iter()
        .filter(|object| json_text(object, "\"media.class\"") == Some("Audio/Sink"))
        .filter_map(|object| {
            let id = json_text(object, "\"object.serial\"")
                .or_else(|| json_text(object, "\"id\""))?
                .to_string();
            let name = json_text(object, "\"node.name\"").unwrap_or_default();
            let label = json_text(object, "\"node.description\"")
                .or_else(|| json_text(object, "\"node.name\""))?
                .to_string();
            Some((name.to_string(), Sink { id, label }))
        })
        .collect();
    if let Some(default) = default {
        found.sort_by_key(|(name, _)| name != &default);
    }
    found.into_iter().map(|(_, sink)| sink).collect()
}

/// PulseAudio: `index name driver spec state`, tab separated.
fn parse_pactl(list: &str) -> Vec<Sink> {
    let mut found: Vec<(bool, Sink)> = list
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = if line.contains('\t') {
                line.split('\t').collect()
            } else {
                line.split_whitespace().collect()
            };
            let index = fields.first().copied().unwrap_or_default().trim();
            let name = fields.get(1).copied().unwrap_or_default().trim();
            let state = fields.get(4).copied().unwrap_or_default().trim();
            let id = if name.is_empty() { index } else { name };
            if id.is_empty() {
                return None;
            }
            Some((
                state != "RUNNING",
                Sink {
                    id: id.to_string(),
                    label: id.to_string(),
                },
            ))
        })
        .collect();
    found.sort_by_key(|(not_running, _)| *not_running);
    found.into_iter().map(|(_, sink)| sink).collect()
}

/// WirePlumber: the `Sinks:` block, lines like
/// `│  *   48. Built-in Audio Analog Stereo  [vol: 0.60]`. Last resort: the id
/// is the PipeWire object index, which `pw-play --target` resolves too.
fn parse_wpctl_status(status: &str) -> Vec<Sink> {
    let mut found: Vec<(bool, Sink)> = Vec::new();
    let mut inside = false;
    for line in status.lines() {
        if line.contains("Sinks:") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if ["Sources:", "Devices:", "Filters:", "Streams:", "Clients:"]
            .iter()
            .any(|header| line.contains(header))
        {
            break;
        }
        let body = line.trim_start_matches(|c: char| !c.is_ascii_digit());
        let Some((number, rest)) = body.split_once('.') else {
            continue;
        };
        if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let label = rest.split(" [vol:").next().unwrap_or_default().trim();
        if label.is_empty() {
            continue;
        }
        // The default sink carries a `*` marker before its number.
        let is_default = line.contains('*');
        found.push((
            !is_default,
            Sink {
                id: number.to_string(),
                label: label.to_string(),
            },
        ));
    }
    found.sort_by_key(|(not_default, _)| *not_default);
    found.into_iter().map(|(_, sink)| sink).collect()
}

// ------------------------------------------------------------------- json ---

/// Top-level `{...}` objects of pw-dump's array, split by brace counting while
/// skipping string literals: props can contain braces in names.
fn json_objects(dump: &str) -> Vec<&str> {
    let mut objects = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in dump.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => {
                if depth == 0 {
                    start = index;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    objects.push(&dump[start..=index]);
                }
            }
            _ => {}
        }
    }
    objects
}

/// Value of `key` (written with its quotes) inside one object. Strings are
/// taken verbatim up to the next quote: pw-dump descriptions have no escapes.
fn json_text<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    let after_key = object.find(key)? + key.len();
    let rest = object[after_key..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        Some(&quoted[..quoted.find('"')?])
    } else {
        let end = rest.find([',', '}', '\n']).unwrap_or(rest.len());
        Some(rest[..end].trim())
    }
}

// --------------------------------------------------------------- playback ---

/// Player invocations in preference order, so the argument lists stay testable
/// without going near the sound card. `aplay` only makes sense on the default
/// device: it takes neither a volume nor a target.
fn player_commands(
    path: &str,
    volume: Option<u8>,
    sink: Option<&str>,
) -> Vec<(&'static str, Vec<String>)> {
    let mut commands = Vec::new();

    let mut pw_play = Vec::new();
    if let Some(volume) = volume {
        pw_play.push(format!(
            "--volume={:.2}",
            f32::from(volume.min(100)) / 100.0
        ));
    }
    if let Some(sink) = sink {
        pw_play.push(format!("--target={sink}"));
    }
    pw_play.push(path.to_string());
    commands.push(("pw-play", pw_play));

    let mut paplay = Vec::new();
    if let Some(volume) = volume {
        // paplay wants 0..65535, not 0..1.
        paplay.push(format!(
            "--volume={}",
            u32::from(volume.min(100)) * 65535 / 100
        ));
    }
    if let Some(sink) = sink {
        paplay.push(format!("--device={sink}"));
    }
    paplay.push(path.to_string());
    commands.push(("paplay", paplay));

    if sink.is_none() {
        commands.push(("aplay", vec!["-q".to_string(), path.to_string()]));
    }
    commands
}

fn spawn_detached(program: &str, args: &[String]) -> std::io::Result<()> {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed real output: two sinks, the default one, a sink without serial
    // or description, and a source that must be ignored.
    const PW_DUMP: &str = r#"[
      {
        "id": 57,
        "type": "PipeWire:Interface:Node",
        "info": {
          "props": {
            "media.class": "Audio/Sink",
            "object.serial": 57,
            "node.name": "alsa_output.pci-0000_65_00.6.HiFi__Speaker__sink",
            "node.description": "Ryzen HD Audio Controller Speaker"
          }
        }
      },
      {
        "id": 99,
        "type": "PipeWire:Interface:Node",
        "info": {
          "props": {
            "media.class": "Audio/Sink",
            "object.serial": 5478,
            "node.name": "alsa_output.pci-0000_65_00.1.HiFi__HDMI2__sink",
            "node.description": "Radeon HDMI / DisplayPort 2 Output (Stereo)"
          }
        }
      },
      {
        "id": 120,
        "type": "PipeWire:Interface:Node",
        "info": {
          "props": {
            "media.class": "Audio/Sink",
            "node.name": "alsa_output.usb-Headset"
          }
        }
      },
      {
        "id": 58,
        "type": "PipeWire:Interface:Node",
        "info": {
          "props": {
            "media.class": "Audio/Source",
            "object.serial": 58,
            "node.name": "alsa_input.mic",
            "node.description": "Microphone"
          }
        }
      },
      {
        "id": 0,
        "type": "PipeWire:Interface:Metadata",
        "metadata": [
          {
            "key": "default.configured.audio.sink",
            "type": "Spa:String:JSON",
            "value": { "name": "alsa_output.pci-0000_65_00.6.HiFi__Speaker__sink" }
          },
          {
            "key": "default.audio.sink",
            "type": "Spa:String:JSON",
            "value": { "name": "alsa_output.pci-0000_65_00.1.HiFi__HDMI2__sink" }
          }
        ]
      }
    ]"#;

    fn sink(id: &str, label: &str) -> Sink {
        Sink {
            id: id.to_string(),
            label: label.to_string(),
        }
    }

    #[test]
    fn pw_dump_lists_sinks_with_serial_ids_and_default_first() {
        assert_eq!(
            parse_pw_dump(PW_DUMP),
            vec![
                sink("5478", "Radeon HDMI / DisplayPort 2 Output (Stereo)"),
                sink("57", "Ryzen HD Audio Controller Speaker"),
                sink("120", "alsa_output.usb-Headset"),
            ]
        );
    }

    #[test]
    fn pactl_short_list_puts_the_running_sink_first() {
        let list = "57\talsa_output.pci-0000_65_00.6.HiFi__Speaker__sink\tPipeWire\ts32le ch 2 48000 Hz\tSUSPENDED\n\
                    5478\talsa_output.pci-0000_65_00.1.HiFi__HDMI2__sink\tPipeWire\ts32le ch 2 48000 Hz\tRUNNING\n";
        assert_eq!(
            parse_pactl(list),
            vec![
                sink(
                    "alsa_output.pci-0000_65_00.1.HiFi__HDMI2__sink",
                    "alsa_output.pci-0000_65_00.1.HiFi__HDMI2__sink"
                ),
                sink(
                    "alsa_output.pci-0000_65_00.6.HiFi__Speaker__sink",
                    "alsa_output.pci-0000_65_00.6.HiFi__Speaker__sink"
                ),
            ]
        );
    }

    #[test]
    fn wpctl_status_reads_the_sinks_block_only() {
        let status = "\
Audio
 ├─ Devices:
 │      43. Radeon High Definition Audio Controller [alsa]
 │  
 ├─ Sinks:
 │      57. Ryzen HD Audio Controller Speaker   [vol: 1.00]
 │  *   99. Radeon HDMI / DisplayPort 2 Output (Stereo) [vol: 1.00]
 │  
 ├─ Sources:
 │  *   59. Ryzen Digital Microphone [vol: 1.00]
";
        assert_eq!(
            parse_wpctl_status(status),
            vec![
                sink("99", "Radeon HDMI / DisplayPort 2 Output (Stereo)"),
                sink("57", "Ryzen HD Audio Controller Speaker"),
            ]
        );
    }

    #[test]
    fn pw_play_and_paplay_get_volume_and_target_arguments() {
        let commands = player_commands("/tmp/ping.oga", Some(80), Some("5478"));
        assert_eq!(commands[0].0, "pw-play");
        assert_eq!(
            commands[0].1,
            vec!["--volume=0.80", "--target=5478", "/tmp/ping.oga"]
        );
        assert_eq!(commands[1].0, "paplay");
        assert_eq!(
            commands[1].1,
            vec!["--volume=52428", "--device=5478", "/tmp/ping.oga"]
        );
        assert_eq!(commands.len(), 2, "aplay cannot target a sink");
    }

    #[test]
    fn players_without_options_play_the_file_and_aplay_is_last_resort() {
        let commands = player_commands("/tmp/ping.wav", None, None);
        assert_eq!(commands[0].1, vec!["/tmp/ping.wav"]);
        assert_eq!(commands[1].1, vec!["/tmp/ping.wav"]);
        assert_eq!(
            commands[2],
            ("aplay", vec!["-q".to_string(), "/tmp/ping.wav".to_string()])
        );
    }

    #[test]
    fn missing_file_is_reported_without_starting_a_player() {
        let error = play("/nonexistent/mountain-climber-ping.wav", Some(50), None).unwrap_err();
        assert_eq!(
            error,
            "file audio inesistente: /nonexistent/mountain-climber-ping.wav"
        );
    }
}
