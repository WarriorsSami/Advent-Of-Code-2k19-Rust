#!/usr/bin/env python3
"""Builds the interactive workshop page from the Markdown in this folder.

    python3 workshop/build.py

Reads workshop/README.md, workshop/glossary.md and workshop/modules/*.md,
renders them with a small Markdown converter (only the subset these files
use), turns each "### Quiz" section into clickable questions and each
`<!-- try: ... -->` comment into a "Try it in the Lab" button, and writes
workshop/site/index.html from workshop/site/template.html.

The Markdown stays the single source: edit it, then re-run this script.
"""

import html
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent
SITE = ROOT / "site"
PARTS = {
    "I": ("The machine", range(1, 6)),
    "II": ("The debugger", range(6, 11)),
    "III": ("Seeing ahead", range(11, 13)),
}

LIST_RE = re.compile(r"^(\s*)([-*]|\d+\.)\s+(.*)$")


# ── inline ────────────────────────────────────────────────────────────────

def map_href(href):
    """Turns a Markdown link target into an in-page anchor, an external URL,
    or None for repository source paths (shown as labels, not links)."""
    if href.startswith(("http://", "https://")):
        return href, True
    path = href.split("#")[0]
    name = path.rsplit("/", 1)[-1]
    if name.endswith(".md"):
        m = re.match(r"(\d\d)-", name)
        if m:
            return "#m" + m.group(1), False
        if name == "glossary.md":
            return "#glossary", False
        if name == "README.md":
            return "#start", False
    return None, False


def inline(text):
    codes = []

    def stash(m):
        codes.append("<code>" + html.escape(m.group(1), quote=False) + "</code>")
        return "\x00%d\x00" % (len(codes) - 1)

    text = re.sub(r"`([^`]+)`", stash, text)
    text = html.escape(text, quote=False)

    def link(m):
        label, href = m.group(1), m.group(2)
        target, external = map_href(html.unescape(href))
        if target is None:
            path = re.sub(r"^(\.\./)+", "", html.unescape(href))
            return '<span class="srcpath" title="%s in the repository">%s</span>' % (
                html.escape(path), label)
        if external:
            return '<a href="%s" target="_blank" rel="noopener">%s</a>' % (html.escape(target), label)
        return '<a href="%s">%s</a>' % (target, label)

    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link, text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"(?<![*\w])\*(?![\s*])(.+?)(?<![\s*])\*(?![*\w])", r"<em>\1</em>", text)
    return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], text)


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


# ── blocks ────────────────────────────────────────────────────────────────

def starts_block(line):
    s = line.strip()
    return (not s or s.startswith(("```", "#", "|", ">", "<")) or LIST_RE.match(line) is not None
            or s == "---")


def split_row(line):
    cells, cur, in_code = [], "", False
    for ch in line.strip().strip("|"):
        if ch == "`":
            in_code = not in_code
        if ch == "|" and not in_code:
            cells.append(cur.strip())
            cur = ""
        else:
            cur += ch
    cells.append(cur.strip())
    return cells


def render_table(rows):
    head, body = split_row(rows[0]), [split_row(r) for r in rows[2:]]
    out = ['<div class="table-wrap"><table><thead><tr>']
    out += ["<th>%s</th>" % inline(c) for c in head]
    out.append("</tr></thead><tbody>")
    for r in body:
        out.append("<tr>" + "".join("<td>%s</td>" % inline(c) for c in r) + "</tr>")
    out.append("</tbody></table></div>")
    return "".join(out)


def parse_list(lines, i):
    first = LIST_RE.match(lines[i])
    indent, ordered = len(first.group(1)), first.group(2)[0].isdigit()
    items = []
    while i < len(lines):
        m = LIST_RE.match(lines[i])
        if not (m and len(m.group(1)) == indent and m.group(2)[0].isdigit() == ordered):
            break
        text_start = m.start(3)
        body = [m.group(3)]
        i += 1
        while i < len(lines):
            line = lines[i]
            lead = len(line) - len(line.lstrip())
            if not line.strip():
                k = i + 1
                while k < len(lines) and not lines[k].strip():
                    k += 1
                if k < len(lines) and len(lines[k]) - len(lines[k].lstrip()) > indent:
                    body.append("")
                    i += 1
                    continue
                break
            if lead > indent:
                body.append(line[min(lead, text_start):])
                i += 1
            else:
                break
        items.append(body)
    return items, ordered, i


def render_item(body):
    text = body[0]
    box = ""
    m = re.match(r"\[( |x)\]\s+(.*)", text)
    if m:
        box = '<span class="task" aria-hidden="true">%s</span>' % ("✓" if m.group(1) == "x" else "")
        body = [m.group(2)] + body[1:]
    if all(line.strip() and not LIST_RE.match(line) for line in body[1:]):
        return box + inline(" ".join(line.strip() for line in body))
    inner = render_blocks(body, "")
    if inner.count("<p>") == 1 and inner.startswith("<p>"):
        inner = inner[3:].replace("</p>", "", 1)
    return box + inner


def try_button(spec):
    fields = {}
    for part in spec.split(";"):
        if "=" in part:
            k, v = part.split("=", 1)
            fields[k.strip()] = v.strip()
    label = fields.pop("label", "Try it")
    attrs = " ".join('data-%s="%s"' % (k, html.escape(v)) for k, v in fields.items())
    return ('<p class="try-row"><button type="button" class="try" %s>'
            '<span class="try-kicker">Try it in the Lab</span><span>%s</span></button></p>'
            % (attrs, html.escape(label)))


QUIZ_COUNT = [0]


def parse_quiz(lines, i, prefix, level):
    """Parses questions until the next heading at `level` or above."""
    questions = []
    while i < len(lines):
        s = lines[i].strip()
        if re.match(r"#{1,%d} " % level, s):
            break
        q = re.match(r"^\*\*(\d+)\.\s+(.*)\*\*$", s)
        if not q:
            i += 1
            continue
        question = {"text": q.group(2), "opts": [], "answer": None, "why": []}
        i += 1
        while i < len(lines) and not lines[i].strip().startswith("<details"):
            o = re.match(r"^- \((\w)\)\s+(.*)$", lines[i].strip())
            if o:
                question["opts"].append((o.group(1), o.group(2)))
            i += 1
        i += 1  # <details> line
        while i < len(lines) and not lines[i].strip().startswith("</details>"):
            s2 = lines[i].strip()
            a = re.match(r"^\*\*\((\w)\)\*\*\s*(.*)$", s2)
            if a:
                question["answer"] = a.group(1)
                question["why"].append(a.group(2))
            elif s2 and question["answer"]:
                question["why"].append(s2)
            i += 1
        i += 1
        questions.append(question)

    out = ['<div class="quiz" data-module="%s">' % prefix,
           '<div class="quiz-head"><h4 id="%s-quiz">Quiz</h4>'
           '<p class="quiz-score" data-score-for="%s" aria-live="polite"></p>'
           '<button type="button" class="quiz-reset" data-reset="%s">Retake</button></div>'
           % (prefix, prefix, prefix)]
    for n, q in enumerate(questions, 1):
        keys = [k for k, _ in q["opts"]]
        correct = keys.index(q["answer"])
        qid = "%s-q%d" % (prefix, n)
        out.append('<div class="q" id="%s" data-answer="%d">' % (qid, correct))
        out.append('<p class="q-text"><span class="q-num">%d</span><span>%s</span></p><ol class="opts">'
                   % (n, inline(q["text"])))
        for idx, (k, t) in enumerate(q["opts"]):
            out.append('<li><button type="button" class="opt" data-i="%d"><span class="opt-key">%s</span>'
                       '<span class="opt-text">%s</span></button></li>' % (idx, k, inline(t)))
        out.append('</ol><div class="why" hidden><p><strong>Answer (%s).</strong> %s</p></div></div>'
                   % (q["answer"], inline(" ".join(q["why"]))))
        QUIZ_COUNT[0] += 1
    out.append("</div>")
    return "".join(out), i


def render_blocks(lines, prefix, shift=0):
    out, i = [], 0
    while i < len(lines):
        line = lines[i]
        s = line.strip()
        if not s:
            i += 1
        elif s.startswith("```"):
            lang = s[3:].strip()
            j = i + 1
            while j < len(lines) and lines[j].strip() != "```":
                j += 1
            code = "\n".join(lines[i + 1:j])
            if lang == "mermaid":
                out.append('<figure class="diagram"><pre class="mermaid">%s</pre></figure>'
                           % html.escape(code, quote=False))
            else:
                out.append('<pre class="code"><code>%s</code></pre>' % html.escape(code, quote=False))
            i = j + 1
        elif re.match(r"#{1,6} ", s):
            level = len(s) - len(s.lstrip("#"))
            text = s[level:].strip()
            if text == "Quiz":
                quiz, i = parse_quiz(lines, i + 1, prefix, level)
                out.append(quiz)
                continue
            h = min(level + shift, 6)
            out.append('<h%d id="%s">%s</h%d>' % (h, (prefix + "-" if prefix else "") + slug(text), inline(text), h))
            i += 1
        elif s == "---":
            out.append("<hr>")
            i += 1
        elif s.startswith("<!--"):
            m = re.match(r"<!--\s*try:(.*?)-->", s)
            if m:
                out.append(try_button(m.group(1)))
            i += 1
        elif s.startswith("<"):
            out.append(line)
            i += 1
        elif s.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].strip().startswith("|"):
                rows.append(lines[i])
                i += 1
            out.append(render_table(rows))
        elif s.startswith(">"):
            inner = []
            while i < len(lines) and lines[i].strip().startswith(">"):
                inner.append(re.sub(r"^\s*> ?", "", lines[i]))
                i += 1
            cls = ("bigidea" if inner[0].startswith("**Big idea") else
                   "plain" if inner[0].startswith("**In plain words") else "note")
            out.append('<blockquote class="%s">%s</blockquote>' % (cls, render_blocks(inner, prefix, shift)))
        elif LIST_RE.match(line):
            items, ordered, i = parse_list(lines, i)
            tag = "ol" if ordered else "ul"
            out.append("<%s>%s</%s>" % (tag, "".join("<li>%s</li>" % render_item(b) for b in items), tag))
        else:
            para = [s]
            i += 1
            while i < len(lines) and not starts_block(lines[i]):
                para.append(lines[i].strip())
                i += 1
            text = " ".join(para)
            if text.startswith("*Figure") and text.endswith("*"):
                out.append('<p class="caption">%s</p>' % inline(text[1:-1]))
            else:
                out.append("<p>%s</p>" % inline(text))
    return "\n".join(out)


# ── page ──────────────────────────────────────────────────────────────────

def module_section(path):
    lines = path.read_text().splitlines()
    num = path.name[:2]
    title = re.sub(r"^#\s*Module \d\d\s*[—-]\s*", "", lines[0]).strip()
    part = next(p for p, (_, r) in PARTS.items() if int(num) in r)
    body = render_blocks(lines[1:], "m" + num, shift=1)
    md = "md/modules/" + path.name
    return title, (
        '<section class="module" id="m%s" aria-labelledby="m%s-title">'
        '<header class="module-head"><p class="eyebrow">Part %s · Module %s</p>'
        '<h2 id="m%s-title">%s</h2><div class="module-tools">'
        '<span class="score-chip" data-score-for="m%s"></span>'
        '<button type="button" class="raw-btn" data-md="%s">View Markdown</button></div></header>'
        '<div class="prose">%s</div></section>'
        % (num, num, part, num, num, html.escape(title), num, md, body))


def main():
    template = (SITE / "template.html").read_text()
    modules = sorted((ROOT / "modules").glob("*.md"))

    readme = (ROOT / "README.md").read_text().splitlines()
    # Drop the title and subtitle: the page's hero shows them.
    while readme and not readme[0].startswith("This workshop"):
        readme.pop(0)
    start = render_blocks(readme, "start", shift=1)

    glossary_lines = (ROOT / "glossary.md").read_text().splitlines()[1:]
    glossary = render_blocks(glossary_lines, "glossary", shift=1)

    nav, sections = [], []
    for part, (name, rng) in PARTS.items():
        nav.append('<li class="nav-part"><span>Part %s · %s</span><ol>' % (part, name))
        for path in modules:
            num = int(path.name[:2])
            if num in rng:
                title, section = module_section(path)
                sections.append(section)
                nav.append('<li><a href="#m%02d"><span class="nav-num">%02d</span>%s'
                           '<span class="nav-score" data-score-for="m%02d"></span></a></li>'
                           % (num, num, html.escape(title), num))
        nav.append("</ol></li>")

    files = ["README.md", "glossary.md"] + ["modules/" + p.name for p in modules]
    file_list = "".join(
        '<li><button type="button" class="raw-btn file" data-md="md/%s"><code>workshop/%s</code></button></li>'
        % (f, f) for f in files)

    page = (template
            .replace("<!--NAV-->", "".join(nav))
            .replace("<!--START-->", start)
            .replace("<!--MODULES-->", "\n".join(sections))
            .replace("<!--GLOSSARY-->", glossary)
            .replace("<!--FILES-->", file_list)
            .replace("<!--QUIZ_TOTAL-->", str(QUIZ_COUNT[0]))
            .replace("/*INTCODE_JS*/", (SITE / "intcode.js").read_text()))
    (SITE / "index.html").write_text(page)
    (SITE / "files.json").write_text(json.dumps(
        {"md/" + f: "workshop/" + f for f in files}, indent=2) + "\n")
    print("wrote %s: %d modules, %d quiz questions, %d KB"
          % ((SITE / "index.html").relative_to(ROOT.parent), len(modules), QUIZ_COUNT[0],
             len(page.encode()) // 1024))


if __name__ == "__main__":
    main()
