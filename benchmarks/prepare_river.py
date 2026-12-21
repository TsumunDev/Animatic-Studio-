"""Build the six-shot technical rehearsal from a trusted local Vallée copy and normalized models."""
from pathlib import Path
import copy
import hashlib
import json
import math
import random
import shutil
import struct
import wave

BASE = Path(__file__).resolve().parents[1]
SOURCE = BASE / "examples/Studio-1.8.0/Vallee"
QA = BASE / "target/qa20"


def read(path):
    if path.is_symlink() or path.stat().st_size > 4 << 20:
        raise ValueError("Invalid input fixture")
    return json.loads(path.read_bytes())


def encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False).encode()


def save(path, value):
    with path.open("xb") as out:
        out.write(encode(value))


def reference_audio(root):
    # Short guide cues only. No dialogue recording or licensed effects.
    folder = root / "audio"
    folder.mkdir()
    rand = random.Random(168)
    for name, duration, freq in [("pas", .35, 88), ("repere", .55, 523), ("coffre", .18, 194), ("rive", 2.98, 0)]:
        data = bytearray()
        state = 0.
        for n in range(round(48000 * duration)):
            t = n/48000
            state = .85*state + .15*rand.uniform(-1, 1)
            if freq:
                value = math.sin(2*math.pi*freq*t)*math.exp(-t*6) + state*.45
            else:
                value = state*.45
            data.extend(struct.pack("<h", round(value * min(1.,t*90,(duration-t)*70)*4400)))
        with wave.open(str(folder / (name + ".wav")), "wb") as stream:
            stream.setparams((1,2,48000,0,"NONE","not compressed"))
            stream.writeframes(data)


def terrain():
    cells = {}
    for x in range(2946, 2973):
        for z in range(-992, -977):
            for y in range(120,124):
                cells[x,y,z] = 0
            cells[x,119,z] = 1
            if -990 <= z <= -988:
                cells[x,118,z] = 4
                cells[x,119,z] = 11
            if x in (2953,2954) and -990 <= z <= -988:
                cells[x,119,z] = 5
    for x in range(2955,2961):
        for y in range(120,124):
            cells[x,y,-981] = 6 if x in (2955,2960) else 5
    for x in (2956,2959):
        cells[x,121,-981] = 16
    cells[2957,120,-981] = 12
    cells[2957,121,-981] = 13
    cells[2957,122,-981] = 17
    for y in range(120,123):
        cells[2960,y,-986] = 6
    cells[2960,123,-986] = 17
    return cells


def put_states(root, cast, scope):
    key = hashlib.sha256(encode([scope[k] for k in ("world","dimension","series","location")])).hexdigest()
    cells = terrain()
    entries = []
    for n, label in enumerate(["Veille · porte fermée","Passage · porte ouverte"], 1):
        patch = {} if n==1 else {(2957,120,-981):14,(2957,121,-981):15}
        def layer(data):
            return dict(muted=False,locked=False,cells=sorted(data.items()))
        layers = dict(anchor=None,base=layer(cells),event=layer(patch),shots={})
        snapshot = dict(edition=1,next=5,items=[],changes=sorted((cells | patch).items()),layers=layers)
        entries.append(dict(id=n,name=label,event="",scene=scope["scene"],revision=n,
                            parent=None if n==1 else 1,origin=[2896,85,-928],pinned=True,cast=snapshot))
    save(root / f"decor-{key}.states.json", dict(location=key,version=1,entries=entries))
    cast.update(changes=snapshot["changes"],layers=copy.deepcopy(snapshot["layers"]))
    cast["layers"]["anchor"] = [key,2]


def performance(cast):
    tsumun, lye = cast["items"]
    fox = read(QA/"fox.json")
    chest = read(QA/"chest.json")
    cast.update(next=5,items=[tsumun,lye,fox,chest])
    def key(t,x,z,yaw,clip=0,angles=(),start=None):
        return dict(at=t,start=t if start is None else start,pos=[x,120.,z],yaw=yaw,
                    clip=clip,speed=1.,angles=angles)
    a = 2958.88
    b = 2957.65
    walk = [key(0,2962.8,-984.35,76),key(72,2962.8,-984.35,90)]
    for i in range(1,11):
        tilt = 27 if i%2 else -27
        walk.append(key(72+i*8,2962.8+(a-2962.8)*i/10,-984.35,90,
                        angles=[[11,[tilt,0,0]],[14,[-tilt,0,0]],[8,[tilt,0,0]]]))
    tsumun["keys"] = walk + [
        key(161,a,-984.35,89),key(206,a,-984.35,90),
        key(226,a,-984.35,90,angles=[[5,[46,0,0]]]),
        key(240,a,-984.35,90,angles=[[5,[73,0,0]]]),
        key(255,a,-984.35,90,angles=[[5,[73,0,0]]]),
        key(284,a,-984.35,90),key(361,a,-984.35,160),key(377,2957.65,-982.65,178),key(390,2957.5,-980.,180),key(414,2954.,-979.6,90)]
    lye["keys"] = [
        key(0,b,-984.35,-65),key(160,b,-984.35,-84),key(168,b,-984.35,-90),
        key(187,b,-984.35,-90,angles=[[1,[10,7,0]]]),
        key(211,b,-984.35,-90),key(240,b,-984.35,-90,angles=[[7,[71,0,0]]]),
        key(255,b,-984.35,-90,angles=[[7,[71,0,0]]]),
        key(285,b,-984.35,-90),key(378,b,-984.35,-170),
        key(406,2957.5,-980.,-180),key(424,2955.,-979.5,-270)]
    fox.update(name="Renard",keys=[key(0,2963.,-986.7,90),key(285,2963.,-986.7,90,1),
        key(348,2955.,-986.7,90,1,start=285),key(374,2952.,-986.7,90,1,start=285),
        key(426,2947.,-986.7,90,1,start=285)])
    chest.update(name="Coffre",scale=.28,link=dict(target=1,bone=7,offset=[0.,-.44,.05]))


def make_cut(rig, board):
    cameras=[]
    def cam(title, eye, aim, fov):
        x,y,z = [t-v for v,t in zip(eye,aim)]
        view=dict(eye=eye,yaw=math.degrees(math.atan2(-x,z)),
                  pitch=math.degrees(math.atan2(-y, math.hypot(x,z))),
                  fov=fov,ortho=False,scale=64.,aspect=16/9)
        camera=dict(id=1+len(cameras),name=title,locked=False,revision=1,view=view)
        cameras.append(camera)
        return camera
    g = cam("Rive · ensemble",[2964.,124.4,-994.6],[2958.,120.6,-985.6],40)
    first = cam("Marche · départ",[2964.2,121.55,-987.75],[2962.8,121.,-984.35],35)
    end = cam("Marche · arrivée",[2959.4,121.5,-987.55],[2958.55,121.,-984.35],38)
    reply = cam("Lye · réplique",[2958.85,121.53,-985.95],[2957.65,121.53,-984.35],40)
    contact = cam("Coffre · mains",[2958.26,121.41,-986.12],[2958.26,121.13,-984.72],32)
    fox = cam("Passage · départ",[2963.5,120.93,-989.7],[2962.6,120.44,-986.7],33)
    bank = cam("Passage · arrivée",[2953.8,120.9,-989.7],[2953.46,120.44,-986.7],33)
    hold = cam("Sortie · cadre tenu",[2956.6,121.58,-987.4],[2957.5,121.3,-982.4],32)
    portrait=cam("Sortie · verticale",[2956.6,121.58,-987.4],[2957.5,121.3,-982.4],44)
    portrait["view"]["aspect"]=9/16
    cam("Contrechamp · autre axe",[2956.1,121.6,-985.7],[2958.95,121.42,-984.35],27)
    cam("Marche · côté rive",[2961.1,122.,-988.],[2962.8,121.,-984.35],43)
    cam("Rive · vue basse",[2955.8,120.67,-991.],[2958.7,121.1,-984.35],41)
    rig.update(cameras=cameras,next_id=len(cameras)+1,selected=4,revision=1,free=g["view"])
    def cue(at,label,file,track,fixed=False):
        return dict(track=track,label=label,file=file+".wav",at=at,locked=fixed)
    def shot(n,frames,action,framing,camera,poster,why,cont,end=None):
        return dict(id=n,frames=frames,action=action,framing=framing,camera=camera,end=end,
                    notes="",arrow=0,cues=[cue(0,"Rive · témoin","rive",2)],
                    source=None,trim=0,path=[],interpolation="linear" if end else "smooth",tracking=None,
                    card=dict(frame=poster,intent=why,continuity=cont))
    shots=[
        shot(1,72,"Sur la rive","Ensemble",g,26,"Situer l’entrée et la rivière.","Lye attend près de la porte."),
        shot(2,96,"Tsumun approche","Travelling",first,68,"Garder le poteau au premier plan.","Traversée volontaire derrière le poteau.",end),
        shot(3,48,"La réponse de Lye","Contrechamp",reply,16,"Retarder le signe de tête.","Réplique fixe à 7 secondes."),
        shot(4,72,"Le coffre","Insert",contact,24,"Montrer les deux mains.","Contact à 240. Vérifier la prise."),
        shot(5,72,"Le renard longe l’eau","Suivi",fox,36,"Accompagner la course.","Conserver le sens du mouvement.",bank),
        shot(6,72,"Le seuil","Plan fixe",hold,20,"Laisser sortir les personnages.","Tenir le cadre vide avant la fin.")]
    shots[1]["cues"].extend(cue(t,"Pas","pas",1) for t in (8,24,40,56,72,88))
    shots[2]["card"].update(line="Par ici.",gaze="Vers Tsumun")
    shots[2]["cues"].extend([cue(168,"Par ici · repère sonore","repere",0,True),cue(1,"Dernier pas","pas",1)])
    shots[3]["cues"].append(cue(24,"Contact du coffre","coffre",1))
    shots[4]["tracking"]=dict(actor=3,mode="aim",height=.45,lead=2)
    board["cut"].update(next=7,shots=shots,marks=[
        dict(at=i,name=label) for i,label in [(0,"Rivière"),(125,"Derrière le poteau"),(168,"Réplique"),
        (184,"Reprise"),(240,"Contact"),(316,"Course"),(360,"Entrée"),(431,"Dernière image")]])
    board.update(revision=3,pos=dict(head=184,mode="Stage",repeat=False,range=None,follow=True,focus=2))


def main():
    root = QA/"Rive2"
    root.mkdir(exist_ok=False)
    (root/"studio.lock").touch(exist_ok=False)
    for name in ("geonexis.json","locations.json","cover.png"):
        shutil.copyfile(SOURCE/name,root/name)
    shutil.copytree(SOURCE/"takes",root/"takes")
    board_path, = SOURCE.glob("storyboard-*.json")
    rig_path, = SOURCE.glob("cameras-*.json")
    rig,board = read(rig_path),read(board_path)
    assert board["scope"] == board_path.stem.split("-")[1]
    cast=board["cut"]["cast"]
    performance(cast)
    put_states(root,cast,rig["scope"])
    make_cut(rig,board)
    save(root/rig_path.name,rig)
    save(root/board_path.name,board)
    opening=copy.deepcopy(cast)
    for item in opening["items"]:
        item["keys"]=item["keys"][:1]
    save(root/("situation-"+board["scope"]+".json"),dict(version=1,scope=board["scope"],revision=1,cast=opening))
    reference_audio(root)
    print("GX_RIVER",len(encode(board)),len(cast["changes"]),sum(s["frames"] for s in board["cut"]["shots"]))


if __name__=="__main__":
    main()
