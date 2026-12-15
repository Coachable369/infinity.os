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

well("active",(18,17,198,86),157)
well("idle",(197,17,335,86),119)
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
# Reference typography is used for immutable one-word labels. Keep editable values
# and Studio-authored caption overrides as live native text.
captions={"Identity":(72,204,175,242),"Layout":(73,451,163,490),"Appearance":(72,723,221,761),
          "Name":(51,262,119,295),"Text":(52,316,106,349),"Icon":(51,376,108,409),
          "X":(50,505,80,541),"Y":(363,505,391,541),"Width":(51,556,124,591),
          "Height":(363,556,451,591),"Anchor":(51,616,141,650),"Margin":(363,604,457,640),
          "Theme":(51,777,138,812),"Variant":(51,830,145,865),"Radius":(51,886,137,921),"Fill":(51,944,91,979)}
for name,box in captions.items():
    img=source.crop(box).convert("RGBA")
    for y in range(img.height):
        for x in range(img.width):
            r,g,b,_=img.getpixel((x,y))
            alpha=max(0,min(255,round((r-30)*255/196)))
            img.putpixel((x,y),(235,238,242,alpha))
    store("caption"+name,img)
# Use an uninterrupted background patch to define the cool upper highlight.
out=ROOT/"sdk/python/infinitycode_inspector_art.py"
out.write_text('"""Generated reference-derived inspector materials."""\nSKINS = '+repr(skins)+'\n')
