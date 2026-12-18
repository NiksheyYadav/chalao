mod config;
mod headless;

use chalao_core::approval::StdinApprover;
use chalao_core::audit::JsonlAudit;
use chalao_core::secrets::{EnvStore, SecretStore};
use chalao_core::{Agent, AgentConfig, Approver, Desktop, Origin, Outcome, Policy, StopFlag};
use chalao_llm::{LlmModel, ProviderKind, Transcriber};

const HELP: &str = "chalao - voice/text agent that controls your PC (safe by default)

USAGE
  chalao run [--dry-run] [--screen FILE] \"<what to do>\"   do one task now
  chalao listen [--dry-run]                              wait for Ctrl+Alt+Space, then voice/type a task
  chalao key set <provider> | clear <provider>           store/remove an API key (Windows Credential Manager)
  chalao doctor                                          check setup
  chalao --version

Providers: openai gemini anthropic ollama lmstudio openrouter groq
Config: %APPDATA%\\Chalao\\config.json (or $CHALAO_CONFIG). Default: Ollama on this PC, no key, no internet.
Stop at any time: press Esc twice, or touch the mouse/keyboard while Chalao is acting.";

fn secrets() -> Box<dyn SecretStore> {
    #[cfg(windows)]
    {
        Box::new(chalao_win::CredStore)
    }
    #[cfg(not(windows))]
    {
        Box::new(EnvStore)
    }
}

/// Env var (CHALAO_KEY_<NAME>) wins, then the OS store.
struct Layered(Box<dyn SecretStore>);
impl SecretStore for Layered {
    fn get(&self, n: &str) -> Option<String> {
        EnvStore.get(n).or_else(|| self.0.get(n))
    }
    fn set(&self, n: &str, v: &str) -> Result<(), String> {
        self.0.set(n, v)
    }
    fn delete(&self, n: &str) -> Result<(), String> {
        self.0.delete(n)
    }
}

fn say(text: &str, cfg: &config::Config) {
    println!("{text}");
    if cfg.speak {
        #[cfg(windows)]
        {
            // text goes through an environment variable, never into the command line
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak($env:CHALAO_SAY)"])
                .env("CHALAO_SAY", text)
                .status();
        }
    }
}

struct Opts {
    dry_run: bool,
    screen: Option<String>,
    rest: Vec<String>,
}

fn parse_opts(args: &[String]) -> Opts {
    let (mut dry_run, mut screen, mut rest) = (false, None, vec![]);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dry-run" => dry_run = true,
            "--screen" => {
                i += 1;
                screen = args.get(i).cloned();
            }
            _ => rest.push(args[i].clone()),
        }
        i += 1;
    }
    Opts { dry_run, screen, rest }
}

fn make_model(cfg: &config::Config, store: &dyn SecretStore) -> Result<LlmModel, String> {
    let kind = ProviderKind::parse(&cfg.provider).ok_or_else(|| format!("unknown provider \"{}\"", cfg.provider))?;
    Ok(LlmModel::new(kind.build(cfg.base_url.as_deref(), cfg.model.as_deref(), store)?))
}

fn run_task(goal: &str, desktop: &mut dyn Desktop, cfg: &config::Config, store: &dyn SecretStore, approver: &dyn Approver, stop: StopFlag) -> i32 {
    let model_needed = chalao_core::fastpath::parse(goal).is_none();
    let model = match make_model(cfg, store) {
        Ok(m) => m,
        Err(e) if !model_needed => {
            // simple commands work with no model configured at all
            let _ = e;
            LlmModel::new(Box::new(NoModel))
        }
        Err(e) => {
            eprintln!("error: {e}");
            return 2;
        }
    };
    let policy = Policy::default();
    let mut audit = JsonlAudit { path: config::audit_path() };
    let mut agent = Agent { desktop, model: &model, policy: &policy, approver, stop, audit: &mut audit, cfg: AgentConfig { max_steps: cfg.max_steps, ..AgentConfig::default() } };
    let rep = agent.run(goal, Origin::Local);
    for s in &rep.said {
        say(s, cfg);
    }
    match rep.outcome {
        Outcome::Done(s) => {
            say(&s, cfg);
            0
        }
        Outcome::Stopped => {
            eprintln!("stopped.");
            130
        }
        Outcome::StepLimit => {
            eprintln!("gave up: too many steps.");
            1
        }
        Outcome::NeedsUser(q) => {
            say(&q, cfg);
            3
        }
        Outcome::Refused(r) => {
            eprintln!("not done: {r}");
            4
        }
        Outcome::Error(e) => {
            eprintln!("error: {e}");
            2
        }
    }
}

struct NoModel;
impl chalao_llm::Chat for NoModel {
    fn chat(&self, _: &str, _: &str) -> Result<String, String> {
        Err("no model configured".into())
    }
    fn name(&self) -> String {
        "none".into()
    }
}

#[cfg(windows)]
fn windows_parts(stop: &StopFlag) -> Result<(Box<dyn Desktop>, Box<dyn Approver>, std::sync::mpsc::Receiver<()>), String> {
    let hotkeys = chalao_win::Hooks::install(stop.clone())?;
    let d = chalao_win::WinDesktop::new()?;
    let ap = chalao_win::MsgBoxApprover { stop: stop.clone(), timeout: std::time::Duration::from_secs(90) };
    Ok((Box::new(d), Box::new(ap), hotkeys))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = real_main(&args);
    std::process::exit(code);
}

fn real_main(args: &[String]) -> i32 {
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("--help");
    let cfg_path = config::config_path();
    let cfg = match config::load(&cfg_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("config error: {e}");
            return 2;
        }
    };
    let store = Layered(secrets());
    match cmd {
        "--help" | "-h" | "help" => {
            println!("{HELP}");
            0
        }
        "--version" | "-V" => {
            println!("chalao {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "run" => {
            let o = parse_opts(&args[1..]);
            let goal = o.rest.join(" ");
            if goal.trim().is_empty() {
                eprintln!("usage: chalao run \"<what to do>\"");
                return 2;
            }
            let stop = StopFlag::new();
            if o.dry_run || !cfg!(windows) {
                if !o.dry_run {
                    eprintln!("note: this build has no Windows backend; running as --dry-run");
                }
                let mut d = match headless::Headless::load(o.screen.as_deref()) {
                    Ok(d) => d,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                };
                return run_task(&goal, &mut d, &cfg, &store, &StdinApprover, stop);
            }
            #[cfg(windows)]
            {
                let (mut d, ap, _hk) = match windows_parts(&stop) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return 2;
                    }
                };
                return run_task(&goal, d.as_mut(), &cfg, &store, ap.as_ref(), stop);
            }
            #[allow(unreachable_code)]
            2
        }
        "listen" => listen(&args[1..], &cfg, &store),
        "key" => key_cmd(&args[1..], &store),
        "doctor" => doctor(&cfg, &cfg_path, &store),
        other => {
            eprintln!("unknown command \"{other}\"\n\n{HELP}");
            2
        }
    }
}

fn key_cmd(args: &[String], store: &dyn SecretStore) -> i32 {
    let (sub, prov) = (args.first().map(|s| s.as_str()), args.get(1).and_then(|p| ProviderKind::parse(p)));
    let Some(kind) = prov else {
        eprintln!("usage: chalao key set|clear <openai|gemini|anthropic|openrouter|groq>");
        return 2;
    };
    match sub {
        Some("set") => {
            #[cfg(windows)]
            let key = chalao_win::console::read_secret(&format!("Paste your {} API key (hidden), then Enter: ", kind.key_name()));
            #[cfg(not(windows))]
            let key: Result<String, String> = Err("on this OS set the CHALAO_KEY_<PROVIDER> environment variable instead".into());
            match key.and_then(|k| if k.len() < 8 { Err("that does not look like an API key".to_string()) } else { store.set(kind.key_name(), &k) }) {
                Ok(()) => {
                    println!("saved to Windows Credential Manager as Chalao/{}", kind.key_name());
                    0
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    2
                }
            }
        }
        Some("clear") => match store.delete(kind.key_name()) {
            Ok(()) => {
                println!("removed");
                0
            }
            Err(e) => {
                eprintln!("error: {e}");
                2
            }
        },
        _ => {
            eprintln!("usage: chalao key set|clear <provider>");
            2
        }
    }
}

fn doctor(cfg: &config::Config, path: &std::path::Path, store: &dyn SecretStore) -> i32 {
    println!("chalao {}", env!("CARGO_PKG_VERSION"));
    println!("config: {} ({})", path.display(), if path.exists() { "found" } else { "not found, using defaults" });
    println!("audit log: {}", config::audit_path().display());
    println!("provider: {} model: {}", cfg.provider, cfg.model.clone().unwrap_or_else(|| "(default)".into()));
    let mut bad = 0;
    match ProviderKind::parse(&cfg.provider) {
        None => {
            println!("  FAIL unknown provider");
            bad += 1;
        }
        Some(k) => {
            if k.needs_key() {
                if store.get(k.key_name()).is_some() {
                    println!("  ok   API key present (not shown)");
                } else {
                    println!("  FAIL no API key: run `chalao key set {}`", k.key_name());
                    bad += 1;
                }
            } else {
                let base = cfg.base_url.clone().unwrap_or_else(|| k.default_base().to_string());
                let probe = base.trim_end_matches("/v1").to_string();
                match ureq_probe(&probe) {
                    true => println!("  ok   local model server reachable at {probe}"),
                    false => {
                        println!("  FAIL no local model server at {probe} (start Ollama or LM Studio)");
                        bad += 1;
                    }
                }
            }
        }
    }
    println!("speech-to-text: {}", cfg.stt);
    println!("platform: {}", if cfg!(windows) { "Windows backend built in" } else { "no Windows backend in this build (dry-run only)" });
    if bad == 0 { 0 } else { 1 }
}

fn ureq_probe(url: &str) -> bool {
    std::net::TcpStream::connect_timeout(
        &match url.trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/').parse::<std::net::SocketAddr>().or_else(|_| {
            use std::net::ToSocketAddrs;
            url.trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/').to_socket_addrs().ok().and_then(|mut a| a.next()).ok_or(())
        }) {
            Ok(a) => a,
            Err(_) => return false,
        },
        std::time::Duration::from_millis(800),
    )
    .is_ok()
}

fn transcriber(cfg: &config::Config, store: &dyn SecretStore) -> Option<Box<dyn Transcriber>> {
    match cfg.stt.as_str() {
        "whisper_cpp" => Some(Box::new(chalao_llm::WhisperCppServer { base: cfg.stt_base_url.clone().unwrap_or_else(|| "http://127.0.0.1:8178".into()), language: "auto".into() })),
        "openai" => store.get("openai").map(|key| Box::new(chalao_llm::OpenAiStt { base: cfg.stt_base_url.clone().unwrap_or_else(|| "https://api.openai.com/v1".into()), key, model: cfg.stt_model.clone() }) as Box<dyn Transcriber>),
        _ => None,
    }
}

fn listen(args: &[String], cfg: &config::Config, store: &dyn SecretStore) -> i32 {
    let o = parse_opts(args);
    let stop = StopFlag::new();
    #[cfg(windows)]
    let (mut desktop, approver, hotkeys): (Box<dyn Desktop>, Box<dyn Approver>, std::sync::mpsc::Receiver<()>) = if o.dry_run {
        let (_tx, rx) = std::sync::mpsc::channel();
        (Box::new(headless::Headless::load(o.screen.as_deref()).unwrap()), Box::new(StdinApprover), rx)
    } else {
        match windows_parts(&stop) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("error: {e}");
                return 2;
            }
        }
    };
    #[cfg(not(windows))]
    let (mut desktop, approver): (Box<dyn Desktop>, Box<dyn Approver>) = {
        eprintln!("note: no Windows backend in this build; typed dry-run only (press Enter to start a task).");
        (Box::new(headless::Headless::load(o.screen.as_deref()).unwrap()), Box::new(StdinApprover))
    };
    let stt = transcriber(cfg, store);
    println!("Chalao is listening. Press Ctrl+Alt+Space to give a task. Esc twice stops it. Ctrl+C quits.");
    loop {
        #[cfg(windows)]
        if hotkeys.recv().is_err() {
            return 0;
        }
        #[cfg(not(windows))]
        {
            let mut l = String::new();
            if std::io::stdin().read_line(&mut l).unwrap_or(0) == 0 {
                return 0;
            }
        }
        stop.reset();
        let goal = match (&stt, cfg!(windows)) {
            #[cfg(windows)]
            (Some(t), true) => {
                println!("listening...");
                match chalao_win::mic::record_utterance(15).and_then(|pcm| t.transcribe(&chalao_llm::wav_from_pcm16(&pcm, 16000))) {
                    Ok(text) => {
                        println!("heard: {text}");
                        text
                    }
                    Err(e) => {
                        eprintln!("voice error: {e}");
                        continue;
                    }
                }
            }
            _ => {
                eprint!("task> ");
                let mut l = String::new();
                if std::io::stdin().read_line(&mut l).unwrap_or(0) == 0 {
                    return 0;
                }
                l.trim().to_string()
            }
        };
        if goal.is_empty() {
            continue;
        }
        let code = run_task(&goal, desktop.as_mut(), cfg, store, approver.as_ref(), stop.clone());
        println!("(exit {code})");
    }
}
