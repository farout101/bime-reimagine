#!/usr/bin/env bash
# Assemble the GitHub Pages site and its WebAssembly editor page.
set -euo pipefail
cd "$(dirname "$0")/.."

web/build.sh
mkdir -p dist/site
install -m644 web/site/theme.css web/site/theme.js web/site/nav.js web/site/site.css web/site/site.js web/site/downloads.js web/site/docs.js web/site/logo.png web/site/apple-touch-icon.png web/site/social.png web/site/metrics.json dist/site/
install -m644 packaging/windows/burmify-settings.ico dist/site/favicon.ico
python3 - <<'PY'
import re
from hashlib import sha256
from pathlib import Path

source = Path('web/site')
output = Path('dist/site')
footer = (source / 'footer.html').read_text(encoding='utf-8').rstrip().replace('__FOOTER_LOGO__', 'logo.png')
scripts = ('theme.js', 'nav.js', 'site.js', 'downloads.js', 'docs.js')
docs = ('install.html', 'typing.html', 'learning.html', 'engine.html', 'about.html')
pages = ('index.html', 'editor.html', *docs)
versions = {asset: sha256((source / asset).read_bytes()).hexdigest()[:12] for asset in (*scripts, 'site.css', 'theme.css')}
editor = Path('web/index.html').read_text(encoding='utf-8')
editor_styles = editor.split('/* Editor styles start */', 1)[1].split('/* Editor styles end */', 1)[0]
editor_content = editor.split('<!-- Editor content start -->', 1)[1].split('<!-- Editor content end -->', 1)[0]
editor_script = editor.split('<!-- Editor script start -->\n<script>', 1)[1].split('</script>\n<!-- Editor script end -->', 1)[0]
editor_version = sha256(editor_script.encode('utf-8')).hexdigest()[:12]
(output / 'editor.js').write_text(editor_script, encoding='utf-8')

def make_nav(name):
    # One navigation bar for every page: the same groups as the old side menu,
    # each a dropdown (<details>, so it works by click, tap and keyboard).
    groups = [
        ('Get started', 'Start', [('install.html', 'Install'), ('editor.html', 'Try it in your browser')]),
        ('Using Burmify', 'Use', [('typing.html', 'Typing guide'), ('learning.html', 'How it learns')]),
        ('Under the hood', 'Engine', [('engine.html', 'How it chooses words')]),
        ('Project', 'Project', [('about.html', 'About'), ('./#faq', 'FAQ')]),
    ]
    # GitHub is shown as its logo (Octicons mark-github, MIT) with an accessible name.
    github = ('<svg class="github-mark" viewBox="0 0 16 16" width="22" height="22" aria-hidden="true" focusable="false">'
              '<path fill="currentColor" d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 '
              '0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02'
              '-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 '
              '1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33'
              '-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 '
              '1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"/></svg>')
    def group(title, short_title, items):
        here = any(href == name for href, _ in items)
        links = '\n'.join(
            f'            <a href="{href}"' + (' aria-current="page"' if href == name else '') + f'>{label}</a>'
            for href, label in items)
        return (f'        <details class="nav-group{" here" if here else ""}">\n'
                f'          <summary><span class="nav-label">{title}</span><span class="nav-label-short">{short_title}</span>'
                f'<span class="nav-caret" aria-hidden="true"></span></summary>\n'
                f'          <div class="nav-menu">\n{links}\n          </div>\n'
                f'        </details>')
    nav = ('<nav aria-label="Main navigation">\n' + '\n'.join(group(*entry) for entry in groups) + '\n'
           f'        <a class="nav-github" href="https://github.com/farout101/burmify" target="_blank" rel="noopener" aria-label="GitHub" title="GitHub">{github}</a>\n'
           '      </nav>')
    return nav

site_url = 'https://burmify.site/'
# Search engines and link previews: the logo as icon, a preview image, and
# (on the home page) the Organization logo for Google.
organization = ('<script type="application/ld+json">{"@context":"https://schema.org",'
                '"@type":"Organization","name":"Burmify","url":"https://burmify.site/",'
                '"logo":"https://burmify.site/logo.png",'
                '"sameAs":["https://github.com/farout101/burmify"]}</script>')

def head_tags(name, page):
    url = site_url + ('' if name == 'index.html' else name)
    title = re.search(r'<title>(.*?)</title>', page, re.S).group(1).strip()
    found = re.search(r'<meta name="description" content="([^"]*)"', page)
    tags = ['<link rel="icon" href="favicon.ico" sizes="any">',
            '<link rel="icon" type="image/png" sizes="256x256" href="logo.png">',
            '<link rel="apple-touch-icon" href="apple-touch-icon.png">',
            f'<link rel="canonical" href="{url}">',
            '<meta property="og:type" content="website">',
            '<meta property="og:site_name" content="Burmify">',
            f'<meta property="og:title" content="{title}">',
            f'<meta property="og:url" content="{url}">',
            f'<meta property="og:image" content="{site_url}social.png">',
            '<meta property="og:image:width" content="1200">',
            '<meta property="og:image:height" content="630">',
            '<meta property="og:image:alt" content="The Burmify logo and name">',
            '<meta name="twitter:card" content="summary_large_image">']
    if found:
        tags.insert(7, f'<meta property="og:description" content="{found.group(1)}">')
    if name == 'index.html':
        tags.append(organization)
    return '\n  '.join(tags)

for name in pages:
    page = (source / name).read_text(encoding='utf-8')
    assert '<link rel="icon" href="favicon.ico">' in page, name
    page = page.replace('<link rel="icon" href="favicon.ico">', head_tags(name, page), 1)
    page = page.replace('</head>', '<script src="nav.js" defer></script>\n</head>', 1)
    page = page.replace('<!-- Shared site footer -->', footer)
    page = re.sub(r'<nav aria-label="Main navigation">.*?</nav>', lambda _m: make_nav(name), page, count=1, flags=re.S)
    if name == 'editor.html':
        page = page.replace('</head>', f'<style>{editor_styles}</style>\n'
                            f'<script src="editor.js?v={editor_version}" defer></script>\n</head>', 1)
        page = page.replace('<!-- Burmify editor -->', editor_content.strip(), 1)
    if name in docs:
        # Guide pages: "On this page" column on the right; it stays in view,
        # scrolls on its own and highlights the section being read (docs.js).
        page = page.replace('<nav class="story-contents" aria-label="On this page">',
                            '<nav class="story-contents" aria-label="On this page">\n'
                            '      <p class="contents-title">On this page</p>', 1)
        page = page.replace('</body>', '<script src="docs.js" defer></script>\n</body>', 1)
    for asset, version in versions.items():
        attribute = 'src' if asset in scripts else 'href'
        page = page.replace(f'{attribute}="{asset}"', f'{attribute}="{asset}?v={version}"')
    (output / name).write_text(page, encoding='utf-8')

urls = ''.join(f'  <url><loc>{site_url}{name if name != "index.html" else ""}</loc></url>\n' for name in pages)
(output / 'sitemap.xml').write_text(
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    f'{urls}</urlset>\n', encoding='utf-8',
)
(output / 'robots.txt').write_text(f'User-agent: *\nDisallow:\nSitemap: {site_url}sitemap.xml\n', encoding='utf-8')
PY
