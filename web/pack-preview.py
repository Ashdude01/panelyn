"""Packs the demo build (npm run build:demo) into one self-contained HTML file.
Usage: python pack-preview.py OUTPUT.html"""
import base64, glob, io, re, sys

css = io.open(glob.glob('dist/assets/*.css')[0], encoding='utf-8').read()
# Keep woff2 only and embed it: the preview must load nothing from outside.
css = re.sub(r',\s*url\([^)]*\.woff\)\s*format\(["\']woff["\']\)', '', css)
css = re.sub(r'url\((/assets/[^)]*\.woff2)\)',
             lambda m: 'url(data:font/woff2;base64,' + base64.b64encode(open('dist' + m.group(1), 'rb').read()).decode() + ')', css)
assert '/assets/' not in css
js = io.open(glob.glob('dist/assets/*.js')[0], encoding='utf-8').read().replace('</script', '<\\/script')
page = f'''<!DOCTYPE html>
<html lang="hi">
<head>
<meta charset="utf-8">
<title>Panelyn UI preview</title>
<meta name="claude:search" content="A clickable design preview of the Panelyn hosting control panel in thirteen languages, including right-to-left Arabic. Sign in with pre-filled sample values, browse sites, backups and apps, and switch language, light or dark mode and colour palette. All data is made up.">
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>{css}</style>
</head>
<body>
<div id="root"></div>
<script type="module">{js}</script>
</body>
</html>'''
io.open(sys.argv[1], 'w', encoding='utf-8', newline='\n').write(page)
