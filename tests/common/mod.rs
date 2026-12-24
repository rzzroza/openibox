#![allow(dead_code)]
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub struct TestEnv {
    pub dir: tempfile::TempDir,
    pub home: PathBuf,
    pub config: PathBuf,
    pub state: PathBuf,
    pub fake: PathBuf,
    pub bin: PathBuf,
}

impl TestEnv {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let config = dir.path().join("config");
        let state = dir.path().join("state");
        let fake = dir.path().join("fake");
        let bin = dir.path().join("bin");
        for d in [&home, &config, &state, &fake, &bin] {
            fs::create_dir_all(d).unwrap();
        }
        let scripts: Vec<(&str, &str)> = vec![
            (
                "instabox",
                r#"#!/usr/bin/env bash
cmd="$1"; shift || true
case "$cmd" in
  get)
    box="$1"
    st=$(cat "$FAKE_DIR/state_$box" 2>/dev/null || echo "not_found")
    if [ "$st" = "not_found" ]; then echo "not_found" >&2; exit 1; fi
    printf '{"state":"%s"}\n' "$st"; exit 0;;
  list)
    cat "$FAKE_DIR/list.json" 2>/dev/null || echo '[]'; exit 0;;
  create) echo "created $*"; exit 0;;
  start|resume|suspend) echo "$cmd $*" >> "$FAKE_DIR/cmd.log"; echo "$cmd $*"; exit 0;;
  exec)
    echo "$*" >> "$FAKE_DIR/exec.log"
    joined="$*"
    case "$joined" in
      *"grep -o"*) cat "$FAKE_DIR/url" 2>/dev/null; exit 0;;
      *"tar czf"*) cat "$FAKE_DIR/backup_b64" 2>/dev/null; exit 0;;
      *) exit 0;;
    esac;;
  *) exit 0;;
esac
"#,
            ),
            (
                "pgrep",
                "#!/usr/bin/env bash\necho \"123 openibox-guard-loop\"\nexit 0\n",
            ),
            (
                "crontab",
                r#"#!/usr/bin/env bash
if [ "$1" = "-l" ]; then
  if [ -f "$FAKE_DIR/crontab.txt" ]; then cat "$FAKE_DIR/crontab.txt"; exit 0; else exit 1; fi
else
  cat > "$FAKE_DIR/crontab.txt"; exit 0
fi
"#,
            ),
            ("pkill", "#!/usr/bin/env bash\nexit 0\n"),
            ("systemctl", "#!/usr/bin/env bash\nexit 0\n"),
        ];
        for (name, body) in scripts {
            let p = bin.join(name);
            fs::write(&p, body).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        TestEnv {
            dir,
            home,
            config,
            state,
            fake,
            bin,
        }
    }

    pub fn cmd(&self, args: &[&str]) -> Output {
        self.cmd_env(args, &[])
    }

    pub fn cmd_env(&self, args: &[&str], extra: &[(&str, &str)]) -> Output {
        let mut path = self.bin.to_string_lossy().to_string();
        if let Ok(old) = std::env::var("PATH") {
            path.push(':');
            path.push_str(&old);
        }
        let mut c = Command::new(env!("CARGO_BIN_EXE_openibox"));
        c.args(args)
            .env("HOME", &self.home)
            .env("OPENIBOX_HOME", &self.config)
            .env("OPENIBOX_STATE_DIR", &self.state)
            .env("FAKE_DIR", &self.fake)
            .env("PATH", path)
            .env("OPENIBOX_POLL_ATTEMPTS", "1")
            .env("OPENIBOX_POLL_MS", "0")
            .env("OPENIBOX_WAIT_ATTEMPTS", "1")
            .env("OPENIBOX_WAIT_MS", "0")
            .env("OPENIBOX_RECOVERY_ATTEMPTS", "1")
            .env("OPENIBOX_GUARD_RETRY_MS", "0")
            .env("OPENIBOX_GUARD_RESUME_MS", "0")
            .env("OPENIBOX_REPAIR_RETRY_MS", "0")
            .env("COLUMNS", "80");
        for (k, v) in extra {
            c.env(k, v);
        }
        c.output().unwrap()
    }

    pub fn write_config(&self, content: &str) {
        fs::write(self.config.join("ibox.env"), content).unwrap();
    }

    pub fn set_state(&self, box_name: &str, state: &str) {
        fs::write(self.fake.join(format!("state_{}", box_name)), state).unwrap();
    }

    pub fn set_url(&self, url: &str) {
        fs::write(self.fake.join("url"), url).unwrap();
    }

    pub fn opencode_json(&self, content: &str) -> PathBuf {
        let dir = self.home.join(".config/opencode");
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("opencode.json");
        fs::write(&p, content).unwrap();
        p
    }
}

pub fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

pub fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

pub fn exists(p: &Path) -> bool {
    p.exists() || p.is_symlink()
}
