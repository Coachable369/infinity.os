"""Checks upstream geometry managers and widgets in the actual native interpreter."""
import tkinter as tk
from tkinter import ttk

root = tk.Tk()
root.geometry("420x300+80+120")
root.rowconfigure(0, weight=1)
root.columnconfigure(0, weight=1)
selected = tk.IntVar(root, 0)
menu = tk.Menu(root, tearoff=False)
alias_menu = tk.Menu(menu, cursor="left_ptr", tearoff=False)
alias_menu.add_command(label="Choose", command=lambda: selected.set(1))
menu.add_cascade(label="Actions", menu=alias_menu)
root.configure(menu=menu)
alias_menu.invoke(0)
assert selected.get() == 1
root.configure(menu="")
menu.destroy()
frame = ttk.Frame(root)
frame.grid(sticky="nsew")
frame.columnconfigure(0, weight=1)
frame.rowconfigure(1, weight=1)
value = tk.IntVar(root, 2)
spin = ttk.Spinbox(frame, from_=0, to=10, textvariable=value)
spin.grid(row=0, column=0, sticky="ew")
tree = ttk.Treeview(frame, columns=("number",))
tree.grid(row=1, column=0, sticky="nsew")
row = tree.insert("", "end", text="native", values=(17,))
assert tree.item(row, "values") == ("17",)
tree.selection_set(row)
assert tree.selection() == (row,)
root.update()
assert frame.winfo_width() == root.winfo_width(), (frame.winfo_width(), root.winfo_width())
assert tree.winfo_height() > 100 and spin.winfo_width() == frame.winfo_width()
root.geometry("520x400")
root.update()
assert frame.winfo_width() == 520 and frame.winfo_height() == 400, (
    frame.winfo_width(), frame.winfo_height(), root.winfo_width(), root.winfo_height())
panel = tk.Toplevel(root)
panel.transient(root)
assert str(panel.transient()) == str(root)
try:
    root.transient(panel)
except tk.TclError:
    pass
else:
    raise AssertionError("A cyclic transient relationship was accepted")
panel.transient("")
assert not str(panel.transient())
panel.destroy()
root.destroy()
