"""Extract reusable, unlettered nine-slice inspector materials from the approved kit."""
import base64
import io
from pathlib import Path
from PIL import Image, ImageDraw

ROOT=Path(__file__).resolve().parents[2]
source=Image.open(ROOT/"assets/ui-design-kit/default/infinitycode-inspector/reference.png").convert("RGB")
skins={}

# ------------------------=
# FUNC: store
# DESC: Retain both logical and Retina pixel density without nearest-neighbour scaling.
# ------------------=
def store(name,image):
    for factor in (1,2):
        pixels=image.resize((max(1,image.width*factor//2),max(1,image.height*factor//2)),Image.Resampling.LANCZOS)
        output=io.BytesIO()
        pixels.save(output,format="PNG",optimize=True)
        skins[name+str(factor)]=base64.b64encode(output.getvalue()).decode()

# ------------------------=
# FUNC: well
# DESC: Remove only the value or caption, retaining original top, side and corner coverage.
# ------------------=
def well(name,box,sample):
    image=source.crop(box)
    edge=min(16,image.width//4)
    image.paste(image.crop((sample,0,sample+1,image.height)).resize((image.width-2*edge,image.height)),(edge,0))
    store(name,image)

# Both inspector and document tabs use the same SVG shoulders and optical glass.
import runpy
rasterize=runpy.run_path(str(ROOT/"tools/native-python/uikit-tabs.py"))["render"]
for state in ("normal","selected","hover","focus"):
    store("tab"+state,rasterize(ROOT/"assets/ui-design-kit/default/workspace-tabs"/(state+".svg"),2))
well("field",(233,252,605,302),265)
well("number",(185,501,339,549),105)
well("badge",(32,108,125,178),75)
# Only clean corner samples are needed for the rounded card silhouette. The
# central section uses the blank bottom strip from the actual Appearance card.
# Flat center texels keep Tk's tiled nine-slice center continuous at any width.
# ------------------------=
# FUNC: rounded
# DESC: Generate a continuously edged card with antialiased coverage on both target densities.
# ------------------=
def rounded(name,edge,face,outer,radius):
    size=4*radius+2
    img=Image.new("RGB",(size*4,size*4),outer)
    draw=ImageDraw.Draw(img)
    draw.rounded_rectangle((1,1,size*4-2,size*4-2),radius=radius*8,fill=face,outline=edge,width=5)
    store(name,img.resize((size,size),Image.Resampling.LANCZOS))
rounded("panel","#33495D","#142231","#091522",7)
rounded("anchor","#405569","#172636","#142231",5)
# Preserve the rail and outline from the dropdown arrow and selected-object badge.
for name,box in {"chevron":(553,373,592,410),"spark":(507,30,551,76),
                 "down":(36,207,65,237),"rocket":(254,371,302,408)}.items():
    img=source.crop(box).convert("RGBA")
    # Recover the foreground coverage from each light monochrome glyph.
    for y in range(img.height):
        for x in range(img.width):
            r,g,b,_=img.getpixel((x,y))
            alpha=max(0,min(255,round((max(r,g)-46)*255/190)))
            img.putpixel((x,y),(221,224,254,alpha) if name=="spark" else (231,236,243,alpha))
    store(name,img)
out=ROOT/"sdk/python/infinitycode_inspector_art.py"
out.write_text('"""Generated reference-derived inspector materials."""\nSKINS = '+repr(skins)+'\n')
