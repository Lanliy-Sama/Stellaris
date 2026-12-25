#!/usr/bin/env python3
"""One-shot bootstrap for the Stellaris pure-Rust GPUI workspace.

Runs inside a GitHub Actions checkout of Lanliy-Sama/Stellaris (main).

Steps
1. Import from AstralNext/AstralGame (pinned): Flutter UI sources as pixel/
   motion reference, the Rust network core, assets and docs.
2. Rename the product Astral -> Stellaris (text + path names), then restore the
   identifiers that must stay exact: upstream EasyTier fork symbols, the real
   service domain, and the GPL-3.0 §7 attribution of the original project.
3. Strip flutter_rust_bridge from the Rust core so it is a plain rlib.
4. Restore the user-mandated toolchain baseline (.cargo/config.toml) from
   this repository's own history.
5. Commit, remove this script and its workflow, push.
"""

from __future__ import annotations

import os
import pathlib
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
UPSTREAM_URL = "https://github.com/AstralNext/AstralGame.git"
UPSTREAM_REF = "4f0f8d61409be95d9f6878a5e221fae2885bed5f"
TOOLCHAIN_COMMIT = "711b50bdf3dce73c4d5ebf94a41a3fb3ad0fffd7"

IMPORT_PATHS = [
    "lib",
    "test",
    "assets",
    "rust",
    "docs",
    "pubspec.yaml",
    "pubspec.lock",
    "analysis_options.yaml",
    ".metadata",
    "README.md",
    "LICENSE",
    "ADDITIONAL-TERMS.md",
    "THIRD-PARTY-NOTICES.md",
]

# Directories whose files get the product rename.
RENAMED_DIRS = [
    "reference",
    "crates",
    "assets",
    "docs",
]
RENAMED_ROOT_FILES = [
    "README.md",
    "ADDITIONAL-TERMS.md",
    "THIRD-PARTY-NOTICES.md",
]

# Substitutions applied after the rename, in order. Left side must match the
# post-rename text.
RESTORE_SUBSTITUTIONS = [
    # EasyTier fork (ldoubil/EasyTier) branch and in-crate symbols.
    ("main-stellaris", "main-astral"),
    ("stellaris_app_rpc", "astral_app_rpc"),
    ("StellarisAppRpcService", "AstralAppRpcService"),
    ("stellaris_rpc.proto", "astral_rpc.proto"),
    # Real service domain (join links, website, smartdns.conf, gamerules.json).
    ("stellaris.fan", "astral.fan"),
    # Flutter-only upstream plugin; kept exact so the reference stays truthful.
    ("github.com/StellarisNext/vpn_service_plugin", "github.com/AstralNext/vpn_service_plugin"),
    # Wire-visible identifiers of the original network.
    ('instance_name = "StellarisGame"', 'instance_name = "AstralGame"'),
    ("_probeNetworkName = 'stellaris-probe'", "_probeNetworkName = 'astral-probe'"),
    ("Stellaris-Client-UDP/TCP.toml", "Astral-Client-UDP/TCP.toml"),
    ("Stellaris2", "Astral2"),
]
# GPL-3.0 §7 additional terms: derivative works must keep the original name/address.
ATTRIBUTION_SUBSTITUTIONS = [
    ("StellarisNext/StellarisGame", "AstralNext/AstralGame"),
    ("Stellaris Game", "Astral Game"),
]

FRB_LINE_PATTERNS = [
    "use flutter_rust_bridge::frb;",
    "#[frb(opaque)]",
    "#[frb(ignore)]",
    '#[flutter_rust_bridge::frb(ignore)]',
    '#[cfg_attr(not(target_family = "wasm"), flutter_rust_bridge::frb(ignore))]',
    "mod frb_generated;",
    "flutter_rust_bridge::setup_default_user_utils();",
]


def git(*args: str, capture: bool = False) -> str:
    result = subprocess.run(
        ["git", *args],
        cwd=REPO_ROOT,
        check=True,
        text=True,
        capture_output=capture or False,
    )
    return result.stdout if capture else ""


def is_text_file(path: pathlib.Path) -> bool:
    try:
        data = path.read_bytes()
    except OSError:
        return False
    if not data:
        return True
    if b"\x00" in data:
        return False
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        return False
    return True


def rename_product() -> int:
    changed = 0
    for directory in RENAMED_DIRS:
        root = REPO_ROOT / directory
        if not root.is_dir():
            continue
        for path in sorted(root.rglob("*")):
            if path.is_file() and is_text_file(path):
                changed += rewrite(path, lambda s: rename_text(s))
    for name in RENAMED_ROOT_FILES:
        path = REPO_ROOT / name
        if path.is_file() and is_text_file(path):
            changed += rewrite(path, lambda s: rename_text(s))
    # Paths deepest-first so children are renamed before their parents.
    candidates = [
        p
        for directory in RENAMED_DIRS
        if (REPO_ROOT / directory).is_dir()
        for p in (REPO_ROOT / directory).rglob("*")
        if any(token in p.name for token in ("astral", "Astral", "ASTRAL"))
    ]
    candidates.sort(key=lambda p: len(p.parts), reverse=True)
    for path in candidates:
        if not path.exists():
            continue
        new_name = rename_text(path.name)
        if new_name != path.name:
            tracked = subprocess.run(
                ["git", "ls-files", "--error-unmatch", str(path.relative_to(REPO_ROOT))],
                cwd=REPO_ROOT,
                capture_output=True,
            ).returncode == 0
            target = path.with_name(new_name)
            if tracked:
                git("mv", str(path.relative_to(REPO_ROOT)), str(target.relative_to(REPO_ROOT)))
            else:
                path.rename(target)
    return changed


def rename_text(text: str) -> str:
    return text.replace("Astral", "Stellaris").replace("astral", "stellaris").replace("ASTRAL", "STELLARIS")


def restore_external() -> int:
    changed = 0
    for directory in RENAMED_DIRS:
        root = REPO_ROOT / directory
        if not root.is_dir():
            continue
        for path in sorted(root.rglob("*")):
            if path.is_file() and is_text_file(path):
                changed += rewrite(path, apply_restore)
    for name in RENAMED_ROOT_FILES:
        path = REPO_ROOT / name
        if path.is_file() and is_text_file(path):
            changed += rewrite(path, apply_restore)
    return changed


def apply_restore(text: str) -> str:
    for old, new in RESTORE_SUBSTITUTIONS:
        text = text.replace(old, new)
    return text


def restore_attribution() -> int:
    changed = 0
    terms = REPO_ROOT / "ADDITIONAL-TERMS.md"
    if terms.is_file():
        def fix_terms(text: str) -> str:
            for old, new in ATTRIBUTION_SUBSTITUTIONS:
                text = text.replace(old, new)
            return text
        changed += rewrite(terms, fix_terms)
    readme = REPO_ROOT / "README.md"
    if readme.is_file():
        def fix_readme(text: str) -> str:
            lines = []
            for line in text.split("\n"):
                if "GPL-3.0" in line and ("第 7 条" in line or "第7条" in line):
                    for old, new in ATTRIBUTION_SUBSTITUTIONS:
                        line = line.replace(old, new)
                lines.append(line)
            return "\n".join(lines)
        changed += rewrite(readme, fix_readme)
    return changed


def rewrite(path: pathlib.Path, transform) -> int:
    original = path.read_text(encoding="utf-8")
    updated = transform(original)
    if updated != original:
        path.write_text(updated, encoding="utf-8", newline="")
        return 1
    return 0


def strip_frb() -> None:
    core = REPO_ROOT / "crates" / "stellaris-core"
    # Drop generated bridge module.
    generated = core / "src" / "frb_generated.rs"
    if generated.exists():
        git("rm", "-q", "-f", str(generated.relative_to(REPO_ROOT)))

    removed = 0
    for path in sorted((core / "src").rglob("*.rs")):
        original = path.read_text(encoding="utf-8")
        kept = []
        for line in original.split("\n"):
            stripped = line.strip()
            if stripped in FRB_LINE_PATTERNS:
                removed += 1
                continue
            if stripped == "#[flutter_rust_bridge::frb(init)]":
                removed += 1
                continue
            line = line.replace("use crate::frb_generated::StreamSink;", "use crate::events::StreamSink;")
            kept.append(line)
        updated = "\n".join(kept)
        if updated != original:
            path.write_text(updated, encoding="utf-8", newline="")
    print(f"flutter_rust_bridge lines removed: {removed}")

    (core / "src" / "api" / "simple.rs").write_text(
        '''/// 初始化日志器与共享 Tokio 运行时。\n'''
        '''///\n'''
        '''/// 必须在任何 EasyTier 实例创建之前调用，否则启动阶段的日志会丢失。\n'''
        '''pub fn init_app() {\n'''
        '''    crate::et_log::init();\n'''
        '''    crate::api::p2p::ensure_runtime();\n'''
        '''}\n''',
        encoding="utf-8",
        newline="",
    )

    (core / "src" / "events.rs").write_text(
        '''//! 事件流：纯 Rust 的非阻塞订阅通道。\n'''
        '''//!\n'''
        '''//! 取代 flutter_rust_bridge 的 `StreamSink`：核心只负责 `add`，\n'''
        '''//! 订阅端（GPUI 状态层）持有接收端并转发到 UI。\n\n'''
        '''use std::sync::{Arc, Mutex};\n'''
        '''use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};\n\n'''
        '''/// 事件发送端；接收端被丢弃后 [`StreamSink::add`] 返回 `Err`。\n'''
        '''pub struct StreamSink<T> {\n'''
        '''    sender: Arc<Mutex<Option<UnboundedSender<T>>>>,\n'''
        '''}\n\n'''
        '''impl<T> Clone for StreamSink<T> {\n'''
        '''    fn clone(&self) -> Self {\n'''
        '''        Self {\n'''
        '''            sender: self.sender.clone(),\n'''
        '''        }\n'''
        '''    }\n'''
        '''}\n\n'''
        '''impl<T> std::fmt::Debug for StreamSink<T> {\n'''
        '''    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n'''
        '''        f.debug_struct("StreamSink").finish()\n'''
        '''    }\n'''
        '''}\n\n'''
        '''impl<T> StreamSink<T> {\n'''
        '''    /// 新建一对通道：发送端交给核心，接收端交给订阅者。\n'''
        '''    pub fn channel() -> (Self, UnboundedReceiver<T>) {\n'''
        '''        let (sender, receiver) = unbounded_channel();\n'''
        '''        (\n'''
        '''            Self {\n'''
        '''                sender: Arc::new(Mutex::new(Some(sender))),\n'''
        '''            },\n'''
        '''            receiver,\n'''
        '''        )\n'''
        '''    }\n\n'''
        '''    /// 非阻塞推送；无人订阅时返回原值。\n'''
        '''    pub fn add(&self, value: T) -> Result<(), T> {\n'''
        '''        let mut guard = match self.sender.lock() {\n'''
        '''            Ok(guard) => guard,\n'''
        '''            Err(_) => return Err(value),\n'''
        '''        };\n'''
        '''        match guard.as_ref() {\n'''
        '''            Some(sender) => sender.send(value).map_err(|error| error.0),\n'''
        '''            None => Err(value),\n'''
        '''        }\n'''
        '''    }\n'''
        '''}\n\n'''
        '''#[cfg(test)]\n'''
        '''mod tests {\n'''
        '''    use super::*;\n\n'''
        '''    #[test]\n'''
        '''    fn delivers_until_receiver_dropped() {\n'''
        '''        let (sink, mut receiver) = StreamSink::channel();\n'''
        '''        assert!(sink.add(1).is_ok());\n'''
        '''        assert_eq!(receiver.try_recv(), Ok(1));\n'''
        '''        drop(receiver);\n'''
        '''        assert_eq!(sink.add(2), Err(2));\n'''
        '''    }\n'''
        '''}\n''',
        encoding="utf-8",
        newline="",
    )

    lib = core / "src" / "lib.rs"
    lib.write_text(
        '''pub mod api;\n'''
        '''mod et_log;\n'''
        '''pub mod events;\n'''
        '''mod lan_nat;\n''',
        encoding="utf-8",
        newline="",
    )

    manifest = core / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    text = text.replace('name = "rust_lib_stellaris_game"', 'name = "stellaris-core"')
    text = text.replace('crate-type = ["cdylib", "staticlib", "rlib"]', 'crate-type = ["rlib"]')
    text = text.replace('flutter_rust_bridge = "=2.12.0"\n', "")
    manifest.write_text(text, encoding="utf-8", newline="")

    # Upstream's lock pins every transitive dependency: keep it as the workspace
    # lock so the first build resolves exactly what the original app shipped.
    lock = core / "Cargo.lock"
    if lock.exists():
        lock_text = lock.read_text(encoding="utf-8").replace(
            'name = "rust_lib_stellaris_game"', 'name = "stellaris-core"'
        )
        (REPO_ROOT / "Cargo.lock").write_text(lock_text, encoding="utf-8", newline="")
        git("rm", "-q", "-f", str(lock.relative_to(REPO_ROOT)))


def main() -> int:
    os.chdir(REPO_ROOT)
    git("config", "user.name", "Lanliy(AI Edtion)")
    git("config", "user.email", "lanliysama@gmail.com")

    # --- 1. import (pinned commit; fall back to branch head) ----------------
    fetched = subprocess.run(
        ["git", "fetch", "--depth=1", UPSTREAM_URL, UPSTREAM_REF],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
    )
    if fetched.returncode != 0:
        git("fetch", "--depth=1", UPSTREAM_URL, "main")
    upstream = git("rev-parse", "FETCH_HEAD", capture=True).strip()
    print(f"upstream commit: {upstream} (pinned {UPSTREAM_REF})")

    git("checkout", "FETCH_HEAD", "--", *IMPORT_PATHS)

    (REPO_ROOT / "crates").mkdir(exist_ok=True)
    (REPO_ROOT / "reference" / "flutter").mkdir(parents=True, exist_ok=True)
    git("mv", "rust", "crates/stellaris-core")
    for path in ["lib", "test", "pubspec.yaml", "pubspec.lock", "analysis_options.yaml", ".metadata"]:
        git("mv", path, f"reference/flutter/{path}")
    # Generated Dart bridge glue is not a useful reference (the Rust core is the truth).
    generated_dart = REPO_ROOT / "reference" / "flutter" / "lib" / "src" / "rust"
    if generated_dart.is_dir():
        git("rm", "-q", "-r", "-f", str(generated_dart.relative_to(REPO_ROOT)))

    # --- 2. rename + restore -----------------------------------------------
    print(f"text files renamed: {rename_product()}")
    print(f"text files restored (external identifiers): {restore_external()}")
    print(f"attribution restored: {restore_attribution()}")

    # --- 3. de-Flutter the Rust core ----------------------------------------
    strip_frb()

    # --- 4. toolchain baseline from history ---------------------------------
    git("checkout", TOOLCHAIN_COMMIT, "--", ".cargo/config.toml")

    (REPO_ROOT / ".gitignore").write_text(
        "/target\n"
        "**/*.rs.bk\n"
        "/data\n"
        "*.png.bak\n",
        encoding="utf-8",
        newline="",
    )

    # --- 5. commit + self-remove -------------------------------------------
    git("add", "-A")
    git(
        "commit",
        "-m",
        "feat: import Stellaris Game sources (Flutter reference, Rust core, assets) and rename Astral -> Stellaris",
    )
    git("rm", "-q", "-f", ".github/workflows/bootstrap.yml", ".github/scripts/bootstrap_import.py")
    git("commit", "-m", "chore: remove one-shot bootstrap")
    git("push", "origin", "HEAD:main")
    print("bootstrap done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
