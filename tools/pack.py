"""Packs assets/ into packed/: model weights as 16-bit floats (widened back on load), everything zstd-compressed."""
import onnx, numpy as np, zstandard, pathlib
from onnx import numpy_helper as nh, helper, TensorProto as T
def half(m):
    g=m.graph; new=[]; keep=[]; casts=[]
    for t in g.initializer:
        a=nh.to_array(t) if t.data_type==T.FLOAT and t.dims else None
        if a is not None and a.size>=256 and np.abs(a).max()<65000:
            new.append(nh.from_array(a.astype(np.float16),t.name+"_h")); casts.append(helper.make_node("Cast",[t.name+"_h"],[t.name],to=T.FLOAT))
        else: keep.append(t)
    nodes=list(g.node)
    for n in nodes: # weights stored as Constant nodes
        if n.op_type=="Constant":
            for at in n.attribute:
                if at.name=="value" and at.t.data_type==T.FLOAT and at.t.dims:
                    a=nh.to_array(at.t)
                    if a.size>=256 and np.abs(a).max()<65000:
                        new.append(nh.from_array(a.astype(np.float16),n.output[0]+"_h")); casts.append(helper.make_node("Cast",[n.output[0]+"_h"],[n.output[0]],to=T.FLOAT)); n.op_type="_drop"
    drop=set(c.output[0] for c in casts); inputs=[i for i in g.input if i.name not in drop]
    del g.initializer[:]; g.initializer.extend(keep+new); del g.input[:]; g.input.extend(inputs)
    del g.node[:]; g.node.extend(casts+[n for n in nodes if n.op_type!="_drop"]); return m
z=zstandard.ZstdCompressor(level=22); tot=0
for f in ("layout.onnx","det.onnx","rec.onnx","slanet.onnx","libpdfium.dylib","libonnxruntime.dylib"):
    b=pathlib.Path("assets",f).read_bytes(); r=len(b)
    if f.endswith("onnx"): b=half(onnx.load_from_string(b)).SerializeToString()
    c=z.compress(b); pathlib.Path("packed",f+".zst").write_bytes(c); tot+=len(c); print(f"{f:24}{r/1e6:7.1f} -> {len(c)/1e6:6.1f} MB")
print(f"total {tot/1e6:.1f} MB")
