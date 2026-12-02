"""Maintainer-only palette refresh; runtime uses the bundled JSON without network."""
import concurrent.futures
import json
from pathlib import Path
import subprocess

entries=[('dracula','Dracula','dracula-default','dark'),('catppuccin-mocha','Catppuccin Mocha','catppuccin-mocha','dark'),('catppuccin-latte','Catppuccin Latte','catppuccin-latte','light'),('gruvbox-dark','Gruvbox Dark','gruvbox-dark','dark'),('gruvbox-light','Gruvbox Light','gruvbox-light','light'),('nord','Nord','nord-default','dark'),('solarized-dark','Solarized Dark','solarized-dark','dark'),('solarized-light','Solarized Light','solarized-light','light'),('tokyo-night','Tokyo Night','tokyo-night-default','dark'),('rose-pine','Rosé Pine','rose-pine-default','dark'),('one-dark','One Dark','one-dark','dark'),('everforest','Everforest','everforest-dark','dark'),('github-dark','GitHub Dark','github-dark','dark'),('github-light','GitHub Light','github-light','light')]
def fetch(e):
    id,name,slug,mode=e
    url='https://terminalcolors.com/downloads/ghostty/'+slug
    canonical={
        'dracula':'https://raw.githubusercontent.com/dracula/ghostty/main/dracula',
        'catppuccin-mocha':'https://raw.githubusercontent.com/catppuccin/ghostty/main/themes/catppuccin-mocha.conf',
        'catppuccin-latte':'https://raw.githubusercontent.com/catppuccin/ghostty/main/themes/catppuccin-latte.conf',
        'rose-pine':'https://raw.githubusercontent.com/rose-pine/ghostty/main/dist/rose-pine',
    }
    terminal_url=url
    raw=subprocess.check_output(['curl','--silent','--show-error','--fail','--max-time','25','-A','Mozilla/5.0',url]).decode()
    Path('studio-assets/themes/source',id+'.terminalcolors.ghostty').write_text(raw)
    if id in canonical:
        url=canonical[id]
        raw=subprocess.check_output(['curl','--silent','--show-error','--fail','--max-time','25',url]).decode()
    Path('studio-assets/themes/source',id+'.ghostty').write_text(raw)
    values={}
    colors={}
    for line in raw.splitlines():
        if '=' not in line:continue
        k,v=map(str.strip,line.split('=',1))
        if k=='palette':
            index,color=map(str.strip,v.split('=',1));colors[int(index)]=color
        else:values[k]='#'+v.lstrip('#')
    assert len(colors)==16 and values['background'].startswith('#'),(id,raw)
    def mix(a,b,t):return '#'+''.join(f'{round(int(a[i:i+2],16)*(1-t)+int(b[i:i+2],16)*t):02x}' for i in [1,3,5])
    bg,fg=values['background'],values['foreground']
    return dict(id=id,name=name,appearance=mode,background=bg,foreground=fg,accent=colors[4],card=mix(bg,fg,.07),muted=mix(bg,fg,.68),track=mix(bg,fg,.18),yellow=colors[3],red=colors[1],green=colors[2],gradient=[colors[4],colors[6]],palette=[colors[i] for i in range(16)],source=url,discovery_source=terminal_url)
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
    palettes=list(pool.map(fetch,entries))
for mode,bg,fg,card,muted,accent in [('dark','#0a0a0c','#e8e8ec','#17171d','#b8b8c2','#7ac6ff'),('light','#f2f2f7','#1c1c1e','#ffffff','#63636b','#006fe6')]:
    palettes.insert(0,dict(id='macos-'+mode,name='macOS '+mode.title(),appearance=mode,background=bg,foreground=fg,accent=accent,card=card,muted=muted,track='#34343e' if mode=='dark' else '#dcdce2',yellow='#f4bc58' if mode=='dark' else '#946000',red='#ff6b72' if mode=='dark' else '#c82035',green='#72d9a0' if mode=='dark' else '#167347',gradient=[accent,'#79d4c5' if mode=='dark' else '#007d6e'],palette=[bg,'#ff6b72' if mode=='dark' else '#c82035','#72d9a0' if mode=='dark' else '#167347','#f4bc58' if mode=='dark' else '#946000',accent,'#8052c7','#197e8a',fg,muted,'#ff6b72' if mode=='dark' else '#c82035','#72d9a0' if mode=='dark' else '#167347','#f4bc58' if mode=='dark' else '#946000',accent,'#af85ee','#79d4c5',fg],source='Trofeo Studio built-in macOS-inspired palette'))
Path('studio-assets/themes/palettes.json').write_text(json.dumps(palettes,ensure_ascii=False,indent=2)+'\n')
for p in palettes:print(p['id'],p['background'],p['foreground'],p['accent'])
