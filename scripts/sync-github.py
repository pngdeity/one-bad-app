#!/usr/bin/env python3
"""Validate and sync GitHub repository metadata from .github/settings.yml.

Supports the Probot `repository-settings/app` schema (where `repository.topics`
is a comma-separated string) as well as a YAML list of topics. Requires no
third-party packages; PyYAML is used when installed.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

TOPIC_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,49}$")
MAX_TOPICS = 20

PATCH_FIELDS = (
    "description",
    "homepage",
    "has_issues",
    "has_wiki",
    "has_projects",
    "delete_branch_on_merge",
)
SECURITY_FIELDS = (
    ("enable_vulnerability_alerts", "vulnerability-alerts"),
    ("enable_automated_security_fixes", "automated-security-fixes"),
)


def _parse_scalar(raw: str) -> Any:
    value = raw.strip()
    if value in ("true", "True"):
        return True
    if value in ("false", "False"):
        return False
    if value in ("null", "~", ""):
        return None
    if value.startswith('"') and value.endswith('"'):
        return json.loads(value)
    if value.startswith("'") and value.endswith("'"):
        return value[1:-1].replace("''", "'")
    if value == "[]":
        return []
    return value


def _fallback_parse_settings(text: str) -> dict[str, Any]:
    """Minimal stdlib parser for the flat `repository:` mapping in settings.yml."""
    repo: dict[str, Any] = {}
    in_repo = False
    repo_indent: int | None = None
    active_list_key: str | None = None

    for raw_line in text.splitlines():
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        indent = len(raw_line) - len(raw_line.lstrip(" "))
        if indent == 0:
            active_list_key = None
            if stripped == "repository:":
                in_repo = True
                repo_indent = None
            else:
                in_repo = False
            continue
        if not in_repo:
            continue
        if repo_indent is None:
            repo_indent = indent
        if indent > repo_indent and active_list_key and stripped.startswith("- "):
            repo[active_list_key].append(_parse_scalar(stripped[2:]))
            continue
        if indent != repo_indent or ":" not in stripped:
            raise ValueError(f"unsupported settings.yml line: {raw_line}")
        active_list_key = None
        key, _, rest = stripped.partition(":")
        key = key.strip()
        if not rest.strip():
            repo[key] = []
            active_list_key = key
        else:
            repo[key] = _parse_scalar(rest)
    return {"repository": repo}


def load_settings(path: Path) -> dict[str, Any]:
    text = path.read_text(encoding="utf-8")
    try:
        import yaml  # type: ignore[import-untyped]
    except ImportError:
        data: Any = _fallback_parse_settings(text)
    else:
        data = yaml.safe_load(text)
    if not isinstance(data, dict) or not isinstance(data.get("repository"), dict):
        raise ValueError(f"{path}: expected a top-level 'repository:' mapping")
    return data["repository"]


def parse_topics(raw: Any) -> list[str]:
    if raw is None:
        return []
    if isinstance(raw, str):
        items = [part.strip() for part in raw.split(",") if part.strip()]
    elif isinstance(raw, list):
        items = [str(part).strip() for part in raw if str(part).strip()]
    else:
        raise ValueError("repository.topics must be a comma-separated string or list")

    deduped: list[str] = []
    seen: set[str] = set()
    for topic in items:
        if not TOPIC_RE.match(topic):
            raise ValueError(
                f"invalid topic {topic!r}: must match {TOPIC_RE.pattern}"
            )
        if topic not in seen:
            seen.add(topic)
            deduped.append(topic)
    if len(deduped) > MAX_TOPICS:
        raise ValueError(
            f"too many topics ({len(deduped)}): GitHub allows at most {MAX_TOPICS}"
        )
    return deduped


def normalize_settings(
    repo_cfg: dict[str, Any],
) -> tuple[dict[str, Any], list[str] | None, dict[str, bool]]:
    patch: dict[str, Any] = {}
    for key in PATCH_FIELDS:
        if key not in repo_cfg:
            continue
        value = repo_cfg[key]
        if key == "homepage" and value:
            if not isinstance(value, str) or not value.startswith(
                ("http://", "https://")
            ):
                raise ValueError(
                    f"repository.homepage must start with http:// or https://, got {value!r}"
                )
        elif key == "description" and value is not None and not isinstance(value, str):
            raise ValueError("repository.description must be a string")
        elif key not in ("description", "homepage") and not isinstance(value, bool):
            raise ValueError(f"repository.{key} must be a boolean")
        patch[key] = "" if key in ("description", "homepage") and value is None else value

    topics: list[str] | None = None
    if "topics" in repo_cfg:
        topics = parse_topics(repo_cfg["topics"])

    security: dict[str, bool] = {}
    for key, _endpoint in SECURITY_FIELDS:
        if key in repo_cfg:
            value = repo_cfg[key]
            if not isinstance(value, bool):
                raise ValueError(f"repository.{key} must be a boolean")
            security[key] = value

    return patch, topics, security


def _run_gh(args: list[str], *, payload: dict[str, Any] | None = None) -> subprocess.CompletedProcess[str]:
    input_data = json.dumps(payload) if payload is not None else None
    return subprocess.run(
        ["gh", *args],
        input=input_data,
        capture_output=True,
        text=True,
    )


def resolve_repo(explicit: str | None) -> str:
    if explicit:
        return explicit
    proc = _run_gh(["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])
    if proc.returncode != 0 or not proc.stdout.strip():
        detail = (proc.stderr or proc.stdout).strip()
        raise RuntimeError(f"could not resolve repository via gh: {detail}")
    return proc.stdout.strip()


def print_plan(
    patch: dict[str, Any],
    topics: list[str] | None,
    security: dict[str, bool],
) -> None:
    print(
        json.dumps(
            {
                "patch": patch,
                "topics": topics,
                "security": security,
            },
            indent=2,
            sort_keys=True,
        )
    )


def check_live(
    repo: str,
    patch: dict[str, Any],
    topics: list[str] | None,
) -> int:
    proc = _run_gh(["api", f"repos/{repo}"])
    if proc.returncode != 0:
        detail = (proc.stderr or proc.stdout).strip()
        print(f"error: failed to fetch {repo}: {detail}", file=sys.stderr)
        return 1
    live = json.loads(proc.stdout)
    drifts: list[str] = []

    for key, expected in patch.items():
        actual = live.get(key)
        if key in ("description", "homepage") and actual is None:
            actual = ""
        if actual != expected:
            drifts.append(f"  {key}: expected={expected!r} actual={actual!r}")

    if topics is not None:
        actual_topics = sorted(live.get("topics") or [])
        expected_topics = sorted(topics)
        if actual_topics != expected_topics:
            drifts.append(
                f"  topics: expected={expected_topics!r} actual={actual_topics!r}"
            )

    if drifts:
        print(f"GitHub repository metadata drift detected for {repo}:")
        for line in drifts:
            print(line)
        return 1

    print(f"OK: GitHub repository metadata matches settings for {repo}")
    return 0


def apply_live(
    repo: str,
    patch: dict[str, Any],
    topics: list[str] | None,
    security: dict[str, bool],
) -> int:
    if patch:
        proc = _run_gh(["api", "--method", "PATCH", f"repos/{repo}", "--input", "-"], payload=patch)
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout).strip()
            print(f"error: PATCH repos/{repo} failed: {detail}", file=sys.stderr)
            return 1
        print(f"synced fields on {repo}: {', '.join(patch.keys())}")

    if topics is not None:
        proc = _run_gh(
            ["api", "--method", "PUT", f"repos/{repo}/topics", "--input", "-"],
            payload={"names": topics},
        )
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout).strip()
            print(f"error: PUT repos/{repo}/topics failed: {detail}", file=sys.stderr)
            return 1
        print(f"synced topics on {repo} ({len(topics)}): {', '.join(topics)}")

    for key, endpoint in SECURITY_FIELDS:
        if key not in security:
            continue
        method = "PUT" if security[key] else "DELETE"
        proc = _run_gh(["api", "--method", method, f"repos/{repo}/{endpoint}"])
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout).strip()
            print(
                f"warning: {method} repos/{repo}/{endpoint} skipped: {detail}",
                file=sys.stderr,
            )
        else:
            state = "enabled" if security[key] else "disabled"
            print(f"{endpoint}: {state}")

    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--settings",
        default=".github/settings.yml",
        help="path to settings.yml (default: .github/settings.yml)",
    )
    parser.add_argument(
        "--repo",
        default=None,
        help="target OWNER/REPO (default: resolved from gh repo view)",
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--dry-run",
        action="store_true",
        help="validate settings and print normalized payload without calling gh",
    )
    mode.add_argument(
        "--check",
        action="store_true",
        help="compare live GitHub metadata against settings and exit 1 on drift",
    )
    args = parser.parse_args(argv)

    try:
        repo_cfg = load_settings(Path(args.settings))
        patch, topics, security = normalize_settings(repo_cfg)
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    if args.dry_run:
        print_plan(patch, topics, security)
        return 0

    try:
        repo = resolve_repo(args.repo)
    except RuntimeError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    if args.check:
        return check_live(repo, patch, topics)
    return apply_live(repo, patch, topics, security)


if __name__ == "__main__":
    raise SystemExit(main())
