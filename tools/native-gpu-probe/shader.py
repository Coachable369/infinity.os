from pathlib import Path
import sys
header=Path(sys.argv[1])
words=[0x50050,0]
# ------------------------=
# FUNC: emit
# DESC: Emits one length-delimited shader-model-five instruction.
# ------------------=
def emit(op,*args):
 data=[]
 for a in args:data.extend(a if isinstance(a,list) else [a])
 words.append(op|((1+len(data))<<24));words.extend(data)
# ------------------------=
# FUNC: dst
# DESC: Encodes a scalar destination temporary.
# ------------------=
def dst(n):return [0x100012,n]
# ------------------------=
# FUNC: src
# DESC: Encodes an x-selected scalar source temporary.
# ------------------=
def src(n):return [0x10000a,n]
# ------------------------=
# FUNC: imm
# DESC: Encodes one literal integer or float bit pattern.
# ------------------=
def imm(n):return [0x4001,n&0xffffffff]
# ------------------------=
# FUNC: load
# DESC: Loads one aligned raw-buffer word through the declared UAV.
# ------------------=
def load(dest,address):emit(165,dst(dest),src(address),[0x11ee46,0])
rows=16384;blocks=40;weights=rows*blocks*34;inputs=weights;scales=inputs+5120;output=scales+80
emit(155,64,1,1);emit(157,[0x11e000,0]);emit(157,[0x11e000,1]);emit(95,[0x20012]);emit(104,32)
emit(54,dst(0),[0x2000a]) # dispatch thread x
emit(78,dst(1),dst(2),src(0),imm(blocks)) # row, block
emit(35,dst(3),src(0),imm(34),imm(0)) # weight block
emit(35,dst(4),src(2),imm(128),imm(inputs))
emit(54,dst(5),imm(0))
emit(1,dst(6),src(3),imm(0xfffffffc));emit(165,[0x1000f2,8],src(6),[0x11ee46,0])
emit(30,dst(6),src(6),imm(16));emit(165,[0x1000f2,9],src(6),[0x11ee46,0])
emit(30,dst(6),src(6),imm(16));emit(165,[0x1000f2,10],src(6),[0x11ee46,0])
emit(1,dst(15),src(3),imm(2))
for k in range(8):
 lo=[0x10000a+((k%4)<<4),8+k//4];hi=[0x10000a+(((k+1)%4)<<4),8+(k+1)//4]
 emit(85,dst(6),lo,imm(16));emit(41,dst(7),hi,imm(16));emit(60,dst(6),src(6),src(7))
 emit(55,dst(16+k),src(15),hi,src(6))
for chunk in range(8):
 emit(30,dst(7),src(4),imm(chunk*16));emit(165,[0x1000f2,11],src(7),[0x11ee46,0])
 for byte in range(4):
  emit(138,[0x1000f2,12],imm(2),[0x4002,byte*8,byte*8+2,byte*8+4,byte*8+6],src(16+chunk))
  emit(30,[0x1000f2,12],[0x100e46,12],imm(-1))
  emit(139,[0x1000f2,13],imm(8),[0x4002,0,8,16,24],[0x10000a+(byte<<4),11])
  emit(43,[0x1000f2,12],[0x100e46,12]);emit(43,[0x1000f2,13],[0x100e46,13])
  emit(17,dst(14),[0x100e46,12],[0x100e46,13]);emit(0,dst(5),src(5),src(14))

emit(1,dst(7),src(3),imm(0xfffffffc));load(8,7)
emit(1,dst(7),src(3),imm(3));emit(41,dst(7),src(7),imm(3));emit(85,dst(8),src(8),src(7));emit(131,dst(8),src(8))
emit(85,dst(7),src(2),imm(1));emit(35,dst(7),src(7),imm(4),imm(scales));load(9,7)
emit(56,dst(8),src(8),src(9));emit(56,dst(5),src(5),src(8))
emit(35,dst(7),src(0),imm(4),imm(0));emit(166,[0x11e012,1],src(7),src(5));emit(62)
words[1]=len(words)
header.write_text('#include <stdint.h>\nstatic const uint32_t pq_shader[]={'+','.join(hex(w) for w in words)+'};\n')
print(len(words)*4,weights,inputs,scales,output)

words=[0x50050,0]
emit(155,64,1,1);emit(157,[0x11e000,1]);emit(157,[0x11e000,2]);emit(95,[0x20012]);emit(104,4)
emit(54,dst(0),[0x2000a]);emit(35,dst(1),src(0),imm(blocks*4),imm(0));emit(54,dst(2),imm(0))
for i in range(blocks):
 emit(30,dst(3),src(1),imm(i*4));emit(165,dst(3),src(3),[0x11e006,1]);emit(0,dst(2),src(2),src(3))
emit(41,dst(1),src(0),imm(2));emit(166,[0x11e012,2],src(1),src(2));emit(62);words[1]=len(words)
with header.open('a') as f:f.write('static const uint32_t reduce_shader[]={'+','.join(hex(w) for w in words)+'};\n')
