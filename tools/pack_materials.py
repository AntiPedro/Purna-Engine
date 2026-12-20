# Adapted from yuxbie/engine (Sentez Engine), owner's permission
"""python tools/pack_materials.py <output-directory-of-gen_textures.py>"""
import sys, tomllib
from pathlib import Path
from PIL import Image, PngImagePlugin

root = Path('data/materials')
config = tomllib.loads((root/'materials.toml').read_text())
textures = Path(sys.argv[1])
names = 'Plastic Wood Metal Concrete Grass Glass Neon Brick Marble'.split()
names += sorted(set(tomllib.loads((root/'sources.toml').read_text())['materials'])-set(names))
size = 128
atlas = Image.new('RGBA', (size, 2*size*len(names)))
for i, name in enumerate(names):
    props = config['default'] | config['material'].get(name, {})
    def load(kind, mode, fallback):
        if name in ('Plastic','Glass','Neon'):
            return Image.new(mode,(size,size),fallback)
        path = textures/f'{name}.{kind}.png'
        return Image.open(path).convert(mode).resize((size,size),Image.Resampling.LANCZOS)
    rgb = load('color','RGB',(255,255,255))
    rgb.putalpha(load('roughness','L',int(255*props['roughness'])).point(lambda r:r*props['roughness_scale']))
    normal = load('normal','RGB',(128,128,255))
    normal.putalpha(int(255*props['metalness']))
    atlas.paste(rgb,(0,i*size*2))
    atlas.paste(normal,(0,(i*2+1)*size))
meta=PngImagePlugin.PngInfo()
meta.add_text('Origin',"Adapted from yuxbie/engine (Sentez Engine), owner's permission")
meta.add_text('Layers',','.join(names))
atlas.save(root/'pbr.png',pnginfo=meta)
