"""Portable authored control styling and resize constraints for InfinityCode exports."""
import re

PALETTES = {"Ocean":"#2E7BFF", "Lagoon":"#167B82", "Amethyst":"#7253AF", "Graphite":"#374B61"}
ICONS = {'None': '', 'Rocket': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAAB8klEQVR4nI3Uz4uOURQH8PO8ZkaGkUEm5VcpkYUhjQVbESlJydLGZspIauz4CyxsbZWd7JQmDTuUUn4sJISk1IiIacZHd5y33vedZ15z6/Y8zz3nfu/3e873uVUscqAREWWqqmp2sfu6gbV+D+IwruERDuT6knqE9s1zSdiIMdzHH//Gz3yeyZze/4H15HM7vmIGEziHLbiCaQzVKVkIbBu+40FNzgs8zfdqnrSW2dsC9g33sBpnsbUwwaaUe7mANQl0Y7gDU4VZHjKR78+wAqcScG+b3CZV7MfRnMfwEU8KWyxL8IvJeBXu4AOW1sktbOrGSPNQHEmLlMPGO+KNTsBRzGI47fEeL7NWbd7CoQQba9Y+aup1C59wEtdzw2gyK5L7Mm8kY++yw4PzOpw1eJ2JxbBf0rAbOmo8lPa5gfOZP1AHWFjswwmswcoEvZvxflzCZ7zJtfE0+UAnYE9VVSLiYQZuR8RkROyKiFfFIhFR/oK1ETEVETO5bzoiSu2quvr1JMvTKWMyO7kbz3GzyMeFjO/M9cdZ30YnYAFbnr77nf9sGcMdeQdz/Ue6YPNClqlwtcV7RerxrF0jFTSyKcVab1sa1qiT3JcW+JW3R39NTrPTe7BuQf+1bFhfLoKW764XZddrqiNxrkFd4uWS6Ar2F01t7flZTyftAAAAAElFTkSuQmCC', 'Search': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAABmElEQVR4nJWUu0pDQRCGZ84xWkQbG+1FRPQBUkSfQATxBbQX9QFiax87Ky8vIIJCGltBGy2CpVqIlYKo4DV+snGWbOLmJBlY5uycf7/dnZ1dlYgBfc6pas36iYi4VlNVpBcDtJd+W3NCLwYWgEPgAXgBToFVIGf/k25gqfk9/uwW2Aa2gHOLXQIjfkwWMDG/bwOXI5pZ4A6oAkNuTBTK3wE4P2+wJT+J++ebxcZNU7Z+mgWsANc+FjmMfvM7wGuQTw11iap+W7AgIhUviJRHzVJzICJ5ERmzuDYBg2+3gvdWQeuGROTDfH3FrebylNpqqiJSVNWffyrTmq4oIk5zY3GaVEEuVizhBZ8zK6U0yF8eeAKOsw5FrTnABXAPTEV0w8AR8GannbQtcBo3ZBS4spXuAovAHLAJPANfwEwwLummuF3RloFHGvZpV3HSNCdAKUxZ1MKasi1NANPAYBDPARs20bqPdbzXkXga5s3BWqDaFhqA64DIrfGVsWbQkq+ITGiHCT3Uwc6AgY7PWhfQJkDXj28HaBPkF2jhAfgJtxKTAAAAAElFTkSuQmCC', 'Add': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAAA9ElEQVR4nM1UywkCMRScWYMnD+LZPsRCLMQqLMUKxAa824J3L+JBPLiOvOWtxODngYoOhGR3JpOXvJcAAUjqSEr4O0iqvJ9ImvqY7xgm75eS9hHDKui9A7CNCKugYQdA+qRhGKlIQLlAkmQ9szOl/GcGkaxvDEmeAVjLcXKjo3Ekm+9noBWtuVtpALBW+5m1kVk0YwADAIti/tl3tSY5s102W3ByCGD0wNDMus7nqF17yPSvIWkuaRPRpmIi7/Anj4LOt1FfQVJ3DXPCF7DsXZPajkvdV+uwCuosm/UnDXsA+hFhesG3Z7WKPg6/gd0Au1ER7QVHWngzdjAY8QAAAABJRU5ErkJggg==', 'Play': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAABSklEQVR4nK2UO0oEQRCGq3dcN3ADBcFIYVMfJxADQzMNDTyAYLAXEPQAgifQCwiCC5oIXkAFcVExEkxMDQTF4JMeqpnadsZtRyupZqr5+q/XiJQYkFn/LwaMqndAoy7Eqd8E7oANExupA2yo71PYEdCppZYCeAucA7sK/QS2rNqQTSrwAejpeRG4VrB/ZMHcz1KB98CZ6XYT2DFl2A41BbJKtRHwVM8tE58DLhR6CSyZmEsF5vWy6QFd4EPB+0C7FFoFtHEzWtPAoUJvgAkf++3AIiK5Uufcs4j09fuMiHxn/aQwSnlZVaE1nS2d0Qpg03S7DezlGHiLZtMNVRipWgWeFHbsazh0eyhXOAUcKOgFWE/ebwaBPWANeFWYh06Ge0k7TQG8At4V9AisJKuSQWAo/onCfAPGQizphxABw9COA/PxQ3+2Oqq+AJrED7KGnw67AAAAAElFTkSuQmCC', 'Check': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAABF0lEQVR4nM2SsU4CQRRFd1YgdjbEwoaKxsRIZes/UGPHDxj4ABIaCks+wNrG1ojWdjb0NHyChUZijpn1Dkx2d8DdpeAmk5eZee/MnTcTRYcowNixL1i8F5BgNcU74L6SSw92w59uSwM92LVgY82PysCSIuAc+AYe3PraoV5pZ3NtjnJPgSXwprVa7nW3Qd2hinNgIbDJ1AFNoB3qg4rcVR+BL6AVyo+AEbACLvyme/t1xYke4SovL5GucQI8A59pqAcbCNbz9zNyzVRjZynosWJXsKF/SFBsmm2hL4Jeaq8j2PRfsAD0VVDr7MM6z/y1gtAG8CRn75rHhWBO7k8J0gfO/PVSIuWkiLNgoiD20/4YYyjtrqp+AYgbhH9Ttqy6AAAAAElFTkSuQmCC', 'Star': 'iVBORw0KGgoAAAANSUhEUgAAABQAAAAUCAYAAACNiR0NAAAB6klEQVR4nK2UPWhVQRCFz7w8fyAS8AdUECwEG7VSLFTsRIhGCxEsRNBCEH9aIWhhIdgpWNmIaCHYREhpY2OpXZrUUQJiilcZfe99MuYsLi/3JoIOXO7O7syZmTOzK60jQOh/CQYDTgGXgM4/gbHy7QS+syInvTfW5tdZA3MsIpB0RdImScuSbnuvVaIqbZSr1NP5i6SP/u5J2iNp0ckM66LWC5aBplzqaWA7MAQe/U2GOyRt897Q0QeSXknaL2l3RPwE3kk6LOmEpB+27xjna0QsJVgX+ORM+qyWaw7aAY7TLANgDtjYdSYPJM1Impc07SakLETEB3OM10ck7cumSepJuiHpjKSXkvoqIwCcA7KshyM8RtuQAxfN63Spohx0/T/vEp6Zig0Njfq9B9yy7f0ao8nwrA3vFMOswhyWai7Y5u4oWD3Y2ZDU35vXvdZzwAcRkd3vuuytntHnthk2AaZjHkyZ8JnUI2IZOJbNyLWHd84+h+yz+gGpynkN9LzeBbyoxuOx7/K49euN/JUOJo/AN+AtcNNd7wFXfVsWgXngKPAZeNLWkJJdvia1PAUmKrstzrjvYLO1fxPgZQO9AQ7U57UTMAksAHkZ/sxfE4/AwUovXa1pKcEngM1lvxGwcsyZa30r13pgfwGJ3Bx1oQVLKAAAAABJRU5ErkJggg=='}
ANCHORS = {"nw":(0,0),"n":(.5,0),"ne":(1,0),"w":(0,.5),"center":(.5,.5),
           "e":(1,.5),"sw":(0,1),"s":(.5,1),"se":(1,1)}
DEFAULT_STYLE = dict(theme="Ocean",variant="Primary",fill="",radius=8,icon="None",anchor="nw",
                     margins=[0,0,0,0],brief="")

# ------------------------=
# FUNC: validate_style
# DESC: Validate authored control styling and geometry before save or export.
# ------------------=
def validate_style(item):
    authored=item.get("design",{})
    if not isinstance(authored,dict) or set(authored)-set(DEFAULT_STYLE):
        raise ValueError("Invalid control design")
    s = dict(DEFAULT_STYLE, **authored)
    if any(not isinstance(s[k],str) for k in ("theme","variant","anchor","icon","fill","brief")):
        raise ValueError("Invalid control design values")
    if (s["theme"] not in PALETTES or s["variant"] not in ("Primary","Secondary","Outline")
            or s["anchor"] not in ANCHORS or s["icon"] not in ICONS or type(s["radius"]) is not int
            or not 0 <= s["radius"] <= 32 or not isinstance(s["brief"],str) or len(s["brief"]) > 1024
            or (s["fill"] and not re.fullmatch(r"#[0-9A-Fa-f]{6}",s["fill"]))):
        raise ValueError("Choose a valid color, radius, theme and control style")
    m = s["margins"]
    if not isinstance(m,list) or len(m)!=4 or any(type(n) is not int or n<0 for n in m) or m[0]+m[2]>=item["width"] or m[1]+m[3]>=item["height"]:
        raise ValueError("Margins must leave room inside the control")
    return s

STYLE_SOURCE = '''# ------------------------=
# FUNC: style_control
# DESC: Apply a private themed style without changing sibling controls.
# ------------------=
def style_control(widget, spec, color, symbol):
    import tkinter as tk
    from tkinter import ttk
    base = widget.winfo_class()
    if base == "Canvas" or base in ("Listbox","Text"):
        widget.configure(background=color)
        return
    style = ttk.Style(widget)
    name = "Authored"+spec["variant"]+color[1:]+str(spec["radius"])+"."+base
    surface = {"Outline":"#0B1928","Secondary":"#22374B","Primary":color}[spec["variant"]]
    style.configure(name, background=surface, fieldbackground=surface, bordercolor=color,
                    lightcolor=color, darkcolor=surface, foreground="#F0F6FC", troughcolor=surface)
    cache = widget._root().__dict__.setdefault("_control_skins",{})
    if base == "TButton" and name not in cache:
        radius = spec["radius"]
        side = 2*radius + 5
        colors = [tuple(bytes.fromhex(surface[1:])), tuple(bytes.fromhex(color[1:]))]
        images = []
        for mix in (0,.25,-.18):
            img = tk.PhotoImage(master=widget,width=side,height=side)
            rgb = colors[0]
            fill = "#%02x%02x%02x" % tuple(round(c+(255-c)*mix if mix>0 else c*(1+mix)) for c in rgb)
            for y in range(side):
                dy = max(radius-y, y-(side-1-radius), 0)
                inset = round(radius-(radius*radius-dy*dy)**.5)
                img.put(color,to=(inset,y,side-inset,y+1))
                if 0 < y < side-1 and side-inset>inset+2:
                    img.put(fill,to=(inset+1,y,side-inset-1,y+1))
            images.append(img)
        element = name + ".surface"
        style.element_create(element,"image",images[0],("pressed",images[2]),("active",images[1]),
                             border=radius+1,sticky="nswe")
        style.layout(name,[(element,{"sticky":"nswe","children":[("Button.label",{"sticky":""})]})])
        cache[name] = images
    if base == "TButton":
        widget.skin = cache[name]
    widget.configure(style=name)
    if symbol and "image" in widget.keys() and "compound" in widget.keys():
        widget.control_icon=tk.PhotoImage(master=widget,data=symbol)
        widget.configure(image=widget.control_icon,compound="left")
'''
exec(STYLE_SOURCE)

# ------------------------=
# FUNC: placement
# DESC: Return Tk placement with an anchor that follows parent resize and scaled content insets.
# ------------------=
def placement(item, parent_size, scale=1):
    geometry={k:round(item[k]*scale) for k in ("x","y","width","height")}
    if "design" in item:
        s=validate_style(item)
        ax,ay=ANCHORS[s["anchor"]]
        l,t,r,b=s["margins"]
        geometry.update(relx=ax,rely=ay,x=round((item["x"]+l-ax*parent_size[0])*scale),
                        y=round((item["y"]+t-ay*parent_size[1])*scale),
                        width=round((item["width"]-l-r)*scale),height=round((item["height"]-t-b)*scale))
    return geometry


# ------------------------=
# FUNC: reanchor_children
# DESC: Preserve each child's anchored offset when its authored parent changes size.
# ------------------=
def reanchor_children(project,parent,old_size,new_size):
    for child in project["elements"]:
        if child.get("parent")!=parent or "design" not in child:
            continue
        anchor=ANCHORS[validate_style(child)["anchor"]]
        for index,(position,extent) in enumerate((("x","width"),("y","height"))):
            delta=round(anchor[index]*(new_size[index]-old_size[index]))
            child[position]=max(0,min(new_size[index]-child[extent],child[position]+delta))
