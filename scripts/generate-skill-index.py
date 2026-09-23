#!/usr/bin/env python3
"""Scan all skill directories, parse SKILL.md frontmatter, and generate skill-index.json.

Usage: python3 generate-skill-index.py [--output PATH]

Searches:
  1. ~/.omp/agent/managed-skills/
  2. .omp/skills/ (project-level, relative to CWD)
  3. ~/.config/orca/codex-runtime-home/home/skills/.system/

Output: JSON array of {name, description, source, path} objects.
"""

import argparse
import json
import os
import re
import sys
from pathlib import Path


def parse_frontmatter(skill_md: Path) -> dict | None:
    """Extract YAML frontmatter from SKILL.md. Returns {name, description} or None."""
    try:
        text = skill_md.read_text(encoding="utf-8")
    except Exception:
        return None

    # Match YAML frontmatter between --- delimiters
    m = re.match(r"^---\s*\n(.*?)\n---\s*\n", text, re.DOTALL)
    if not m:
        return None

    fm = {}
    for line in m.group(1).splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        # Simple key: value parsing (handles quoted strings)
        kv = re.match(r"^(\w[\w-]*):\s*(.+)$", line)
        if kv:
            key, val = kv.group(1), kv.group(2).strip().strip('"').strip("'")
            fm[key] = val

    if "name" in fm and "description" in fm:
        return fm
    return None


def scan_directory(root: Path, source: str) -> list[dict]:
    """Scan a directory tree for SKILL.md files."""
    skills = []
    if not root.exists():
        return skills

    for skill_md in sorted(root.rglob("SKILL.md")):
        # Skip .system marker files etc
        if skill_md.parent.name.startswith("."):
            continue

        fm = parse_frontmatter(skill_md)
        if fm:
            skills.append({
                "name": fm["name"],
                "description": fm["description"],
                "source": source,
                "path": str(skill_md.parent),
            })
    return skills


def main():
    parser = argparse.ArgumentParser(description="Generate skill index")
    parser.add_argument("--output", "-o", default=None, help="Output path (default: stdout)")
    args = parser.parse_args()

    home = Path.home()
    cwd = Path.cwd()

    # All skill sources
    sources = [
        (home / ".omp" / "agent" / "managed-skills", "managed"),
        (cwd / ".omp" / "skills", "project"),
        (home / ".config" / "orca" / "codex-runtime-home" / "home" / "skills" / ".system", "system"),
    ]

    all_skills = []
    seen_names = set()

    for root, source in sources:
        for skill in scan_directory(root, source):
            if skill["name"] not in seen_names:
                all_skills.append(skill)
                seen_names.add(skill["name"])

    output = json.dumps(all_skills, indent=2)

    if args.output:
        Path(args.output).write_text(output + "\n", encoding="utf-8")
        print(f"Wrote {len(all_skills)} skills to {args.output}", file=sys.stderr)
    else:
        print(output)


if __name__ == "__main__":
    main()
