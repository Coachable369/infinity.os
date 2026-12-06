"""Offline acceptance fixture preparation only: OpenCV never ships or runs in InfinityOS."""
from pathlib import Path
import cv2 as cv
import numpy as np
import json

# Pinned public OpenCV extra fixtures: testdata/cv/face at
# 66eaaea4855a5c4bfa9365c650d0470ba542a6da. Place david1.jpg,
# david2.jpg and 100032540_1.jpg in builds/validation/face-reference.
# Run through build-kit with OpenCV 4.12.0.88; this is host verification only.
root=Path('builds/validation/face-reference')
detector=cv.FaceDetectorYN.create('model-cache/face/yunet.onnx','',(320,320),0.8)
recognizer=cv.FaceRecognizerSF.create('model-cache/face/sface.onnx','')
records={}
for name in ['david1','david2','100032540_1']:
 image=cv.imread(str(root/(name+'.jpg')))
 scale=min(640/image.shape[1],480/image.shape[0])
 resized=cv.resize(image,None,fx=scale,fy=scale)
 frame=np.zeros((480,640,3),np.uint8);frame[:resized.shape[0],:resized.shape[1]]=resized
 small=np.zeros((320,320,3),np.uint8);small[:240]=cv.resize(frame,(320,240),interpolation=cv.INTER_AREA)
 _,faces=detector.detect(small)
 assert faces is not None and len(faces)==1,(name,faces)
 face=faces[0].copy();face[:14]*=2
 crop=recognizer.alignCrop(frame,face)
 embedding=recognizer.feature(crop).flatten()
 embedding.astype('<f4').tofile(root/(name+'.ref.f32'))
 cv.cvtColor(frame,cv.COLOR_BGR2RGB).tofile(root/(name+'.rgb'))
 face.astype('<f4').tofile(root/(name+'.face.f32'))
 cv.imwrite(str(root/(name+'.crop.png')),crop)
 records[name]={'box':face[:4].tolist(),'norm':float(np.linalg.norm(embedding))}
a,b,c=[np.fromfile(root/(n+'.ref.f32'),dtype='<f4') for n in records]
# ------------------------=
# FUNC: cos
# DESC: Computes the independent reference cosine from OpenCV embedding vectors.
# ------------------=
def cos(a,b):
 return float(a@b/(np.linalg.norm(a)*np.linalg.norm(b)))
records['cosines']={'same':cos(a,b),'different1':cos(a,c),'different2':cos(b,c)}
(root/'reference.json').write_text(json.dumps(records,indent=2));print(records['cosines'])
