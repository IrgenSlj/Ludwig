"""Hand-sketched icons: each line drawn separately with overshoot, bow and pressure taper; circles overlap
their start; fills become 45-degree hatching. Seeded per icon name, so an icon is the same on every run.

Source drawings are SVG fragments on a 24-unit grid (path, rect, circle, ellipse). Attributes read:
stroke="#A84A2C" marks the acting part (drawn in the icon's colour), fill="currentColor" hatches the part,
fill="wash" lays a flat tone, fill="solid" fills it in, fill="dots" a dot screen, data-only="fill" leaves a filled part without its outline,
data-dash="on off ..." breaks a path into dashes (an on-length of 0 is a dot), data-w scales the pen for a part."""
import math, random, re, zlib
NUM=re.compile(r"[-+]?(?:\d*\.\d+|\d+\.?)(?:[eE][-+]?\d+)?")

def arc_points(p0, rx, ry, phi, fa, fs, p1, n=24):
    x1,y1=p0; x2,y2=p1
    if rx==0 or ry==0: return [p0,p1]
    c=math.cos(math.radians(phi)); s=math.sin(math.radians(phi))
    dx=(x1-x2)/2; dy=(y1-y2)/2
    xp=c*dx+s*dy; yp=-s*dx+c*dy
    lam=xp*xp/(rx*rx)+yp*yp/(ry*ry)
    if lam>1: rx*=math.sqrt(lam); ry*=math.sqrt(lam)
    num=rx*rx*ry*ry-rx*rx*yp*yp-ry*ry*xp*xp; den=rx*rx*yp*yp+ry*ry*xp*xp
    k=math.sqrt(max(0,num/den))*(-1 if fa==fs else 1)
    cxp=k*rx*yp/ry; cyp=-k*ry*xp/rx
    cx=c*cxp-s*cyp+(x1+x2)/2; cy=s*cxp+c*cyp+(y1+y2)/2
    def ang(ux,uy,vx,vy):
        a=math.atan2(ux*vy-uy*vx, ux*vx+uy*vy); return a
    t1=ang(1,0,(xp-cxp)/rx,(yp-cyp)/ry)
    dt=ang((xp-cxp)/rx,(yp-cyp)/ry,(-xp-cxp)/rx,(-yp-cyp)/ry)
    if not fs and dt>0: dt-=2*math.pi
    if fs and dt<0: dt+=2*math.pi
    out=[]
    for i in range(n+1):
        t=t1+dt*i/n
        out.append((cx+c*rx*math.cos(t)-s*ry*math.sin(t), cy+s*rx*math.cos(t)+c*ry*math.sin(t)))
    return out

def parse_path(d):
    """-> list of segments: ('L',a,b) or ('C',points)"""
    toks=re.findall(r"[MmLlHhVvZzAaCc]|"+NUM.pattern, d)
    i=0; cmd=None; cur=(0,0); start=(0,0); segs=[]; subs=[]
    def num():
        nonlocal i; v=float(toks[i]); i+=1; return v
    while i<len(toks):
        if re.match(r"[A-Za-z]",toks[i]): cmd=toks[i]; i+=1
        rel=cmd.islower(); C=cmd.upper()
        if C=="M":
            x,y=num(),num(); cur=(cur[0]+x,cur[1]+y) if rel else (x,y); start=cur
            if segs: subs.append(segs); segs=[]
            cmd="l" if rel else "L"; continue
        if C=="Z":
            if cur!=start: segs.append(("L",cur,start))
            cur=start; subs.append(segs); segs=[]; continue
        if C=="L":
            x,y=num(),num(); n=(cur[0]+x,cur[1]+y) if rel else (x,y); segs.append(("L",cur,n)); cur=n
        elif C=="H":
            x=num(); n=(cur[0]+x if rel else x,cur[1]); segs.append(("L",cur,n)); cur=n
        elif C=="V":
            y=num(); n=(cur[0],cur[1]+y if rel else y); segs.append(("L",cur,n)); cur=n
        elif C=="A":
            rx,ry,phi,fa,fs,x,y=[num() for _ in range(7)]
            n=(cur[0]+x,cur[1]+y) if rel else (x,y)
            segs.append(("C",arc_points(cur,rx,ry,phi,int(fa),int(fs),n))); cur=n
        elif C=="C":
            v=[num() for _ in range(6)]
            if rel: v=[v[0]+cur[0],v[1]+cur[1],v[2]+cur[0],v[3]+cur[1],v[4]+cur[0],v[5]+cur[1]]
            p0=cur; p1=(v[0],v[1]); p2=(v[2],v[3]); p3=(v[4],v[5]); pts=[]
            for k in range(21):
                t=k/20; u=1-t
                pts.append((u**3*p0[0]+3*u*u*t*p1[0]+3*u*t*t*p2[0]+t**3*p3[0], u**3*p0[1]+3*u*u*t*p1[1]+3*u*t*t*p2[1]+t**3*p3[1]))
            segs.append(("C",pts)); cur=p3
    if segs: subs.append(segs)
    return subs

def attrs(tag):
    return dict(re.findall(r'([\w-]+)="([^"]*)"', tag))

def elements(svg):
    out=[]
    for m in re.finditer(r"<(path|rect|circle|ellipse)\b([^>]*)/?>", svg):
        kind=m.group(1); a=attrs(m.group(2)); out.append((kind,a))
    return out

class Pen:
    def __init__(self, seed, w=1.4): self.r=random.Random(seed); self.w=w; self.paths=[]
    def u(self,a,b): return self.r.uniform(a,b)
    def outline(self, pts, color, w=None, taper=True):
        w=w or self.w
        if len(pts)<2: return
        n=len(pts); L=[]; R=[]
        p0=self.u(0.75,1.05); p1=self.u(0.75,1.05)
        for i,(x,y) in enumerate(pts):
            a=pts[max(i-1,0)]; b=pts[min(i+1,n-1)]
            tx,ty=b[0]-a[0],b[1]-a[1]; l=math.hypot(tx,ty) or 1; nx,ny=-ty/l,tx/l
            t=i/(n-1)
            pr=p0+(p1-p0)*t
            prof=(0.38+0.62*math.sin(math.pi*t)**0.45) if taper else 1
            hw=w*pr*prof/2
            L.append((x+nx*hw,y+ny*hw)); R.append((x-nx*hw,y-ny*hw))
        poly=L+R[::-1]
        self.paths.append(f'<path d="M'+" L".join(f"{x:.2f} {y:.2f}" for x,y in poly)+f'Z" fill="{color}" fill-opacity=".86"/>')
    def line(self, a, b, color, w=None):
        dx,dy=b[0]-a[0],b[1]-a[1]; l=math.hypot(dx,dy)
        if l<0.01: return
        ux,uy=dx/l,dy/l; nx,ny=-uy,ux
        o0=self.u(0.7,2.0) if l>3 else self.u(0.15,0.5)
        o1=self.u(0.7,2.0) if l>3 else self.u(0.15,0.5)
        s=(a[0]-ux*o0+nx*self.u(-.18,.18), a[1]-uy*o0+ny*self.u(-.18,.18))
        e=(b[0]+ux*o1+nx*self.u(-.18,.18), b[1]+uy*o1+ny*self.u(-.18,.18))
        bow=self.u(-0.5,0.5)*min(1,l/9)
        m=((s[0]+e[0])/2+nx*bow,(s[1]+e[1])/2+ny*bow)
        pts=[]
        for k in range(13):
            t=k/12; v=1-t
            pts.append((v*v*s[0]+2*v*t*m[0]+t*t*e[0], v*v*s[1]+2*v*t*m[1]+t*t*e[1]))
        self.outline(pts,color,w)
        if l>9 and self.r.random()<0.35:   # a second, lighter retrace
            k=self.u(-.45,.45); q=[(x+nx*k*0.6+self.u(-.05,.05),y+ny*k*0.6) for x,y in pts[1:-2]]
            self.outline(q,color,(w or self.w)*0.5)
    def curve(self, pts, color, w=None):
        ph=self.u(0,6.3); amp=self.u(0.08,0.2); n=len(pts); out=[]
        for i,(x,y) in enumerate(pts):
            a=pts[max(i-1,0)]; b=pts[min(i+1,n-1)]
            tx,ty=b[0]-a[0],b[1]-a[1]; l=math.hypot(tx,ty) or 1
            off=amp*math.sin(ph+3.1*i/max(n-1,1)*math.pi)
            out.append((x-ty/l*off,y+tx/l*off))
        self.outline(out,color,w)
    def ellipse(self, cx, cy, rx, ry, color, w=None):
        if rx<=1.7 and ry<=1.7: w=(w or self.w)*0.85
        t0=self.u(0,6.28); over=self.u(0.35,0.7) if rx>2 else self.u(0.2,0.4)
        ph=self.u(0,6.28); n=40; pts=[]
        for k in range(n+1):
            t=t0+(2*math.pi+over)*k/n
            wob=1+0.035*math.sin(2*t+ph)+0.03*(k/n)
            pts.append((cx+rx*wob*math.cos(t), cy+ry*wob*math.sin(t)))
        self.outline(pts,color,w)
    def dashes(self, pts, color, dash=2.0, gap=1.9):
        d=[0]
        for i in range(1,len(pts)): d.append(d[-1]+math.dist(pts[i-1],pts[i]))
        total=d[-1]; s=0.2
        def at(x):
            for i in range(1,len(d)):
                if d[i]>=x:
                    t=(x-d[i-1])/((d[i]-d[i-1]) or 1); a=pts[i-1]; b=pts[i]
                    return (a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t)
            return pts[-1]
        while s<total:
            e=min(s+dash*self.u(.8,1.2),total)
            seg=[at(s+(e-s)*k/4) for k in range(5)]
            self.outline(seg,color,self.w*0.9)
            s=e+gap*self.u(.8,1.2)
    def hatch(self, poly, color):
        xs=[p[0] for p in poly]; ys=[p[1] for p in poly]
        tri=len({(round(x,3),round(y,3)) for x,y in poly})==3   # an arrowhead or a tip, at any size
        if tri or (max(xs)-min(xs)<7 and max(ys)-min(ys)<7):   # small: solid, like a filled-in pen mark
            j=[(x+self.u(-.12,.12),y+self.u(-.12,.12)) for x,y in poly]
            self.paths.append('<path d="M'+" L".join(f"{x:.2f} {y:.2f}" for x,y in j)+f'Z" fill="{color}" fill-opacity=".86"/>')
            return
        lo=min(x+y for x,y in poly); hi=max(x+y for x,y in poly)
        step=max(1.7,self.w*0.95)   # spacing follows the pen, so a fitted icon's hatch keeps its tone
        c=lo+step*0.53
        while c<hi:
            hits=[]
            for i in range(len(poly)):
                a=poly[i]; b=poly[(i+1)%len(poly)]
                fa=a[0]+a[1]-c; fb=b[0]+b[1]-c
                if (fa<0)!=(fb<0):
                    t=fa/(fa-fb); hits.append((a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t))
            hits.sort()
            for j in range(0,len(hits)-1,2):
                self.outline([hits[j],hits[j+1]],color,self.w*0.45)
            c+=step
    def steps(self, pts, color, steps, w=None):
        """A broken line after steps (on, off, on, off, ...), an on-length of 0 being a dot; w scales as data-w."""
        w=w or self.w
        d=[0]
        for i in range(1,len(pts)): d.append(d[-1]+math.dist(pts[i-1],pts[i]))
        def at(x):
            for i in range(1,len(d)):
                if d[i]>=x:
                    t=(x-d[i-1])/((d[i]-d[i-1]) or 1); a=pts[i-1]; b=pts[i]
                    return (a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t)
            return pts[-1]
        s=0.0; k=0
        while s<d[-1]:
            n=steps[k%len(steps)]*self.u(.9,1.1)
            if k%2==0:
                if n==0: p=at(s); self.dot(p[0],p[1],w*0.55,color)
                else:
                    e=min(s+n,d[-1]); self.outline([at(s+(e-s)*j/6) for j in range(7)],color,w*0.95)
            s+=n; k+=1
    def dot(self, x, y, r, color):
        """A pen dot: a filled circle, slightly uneven in size."""
        r*=self.u(.85,1.1)
        self.paths.append(f'<path d="M{x-r:.2f} {y:.2f}a{r:.2f} {r:.2f} 0 1 0 {2*r:.2f} 0a{r:.2f} {r:.2f} 0 1 0 {-2*r:.2f} 0Z" fill="{color}" fill-opacity=".86"/>')
    def wash(self, poly, color):
        """A flat, slightly uneven tone, as a brush wash."""
        j=[(x+self.u(-.25,.25),y+self.u(-.25,.25)) for x,y in poly]
        self.paths.append('<path d="M'+" L".join(f"{x:.2f} {y:.2f}" for x,y in j)+f'Z" fill="{color}" fill-opacity=".34"/>')
    def solid(self, poly, color):
        """A part filled in with the pen, as a section through metal is."""
        j=[(x+self.u(-.12,.12),y+self.u(-.12,.12)) for x,y in poly]
        self.paths.append('<path d="M'+" L".join(f"{x:.2f} {y:.2f}" for x,y in j)+f'Z" fill="{color}" fill-opacity=".86"/>')
    def dots(self, poly, color, step=2.1):
        """A staggered dot screen inside poly; the pitch follows the pen, as the hatch's does."""
        step=max(step,self.w*1.15)
        xs=[p[0] for p in poly]; ys=[p[1] for p in poly]
        def inside(x,y):
            c=False
            for i in range(len(poly)):
                a=poly[i]; b=poly[i-1]
                if (a[1]>y)!=(b[1]>y) and x<(b[0]-a[0])*(y-a[1])/(b[1]-a[1])+a[0]: c=not c
            return c
        y=min(ys)+step*0.6; row=0
        while y<max(ys):
            x=min(xs)+step*(0.6+0.5*(row%2))
            while x<max(xs):
                if inside(x,y): self.dot(x+self.u(-.12,.12),y+self.u(-.12,.12),self.w*0.42,color)
                x+=step
            y+=step*0.87; row+=1

def _fit(svg, box):
    """Parse once and scale/centre the drawing so its bounds fill box=(lo,hi) units; returns parsed items."""
    items=[]
    for kind,a in elements(svg):
        if kind=="path": items.append((kind,a,parse_path(a["d"])))
        elif kind=="rect":
            x,y,W,H=(float(a[k]) for k in ("x","y","width","height"))
            items.append((kind,a,[[("L",(x,y),(x+W,y)),("L",(x+W,y),(x+W,y+H)),("L",(x+W,y+H),(x,y+H)),("L",(x,y+H),(x,y))]]))
        else:
            items.append((kind,a,(float(a["cx"]),float(a["cy"]),float(a.get("rx",a.get("r"))),float(a.get("ry",a.get("r"))))))
    if not box: return items
    xs=[];ys=[]
    for kind,a,g in items:
        if kind in ("path","rect"):
            for segs in g:
                for sg in segs:
                    for p in ((sg[1],sg[2]) if sg[0]=="L" else sg[1]): xs.append(p[0]); ys.append(p[1])
        else:
            cx,cy,rx,ry=g; xs+=[cx-rx,cx+rx]; ys+=[cy-ry,cy+ry]
    lo,hi=box; span=hi-lo
    k=min(span/max(max(xs)-min(xs),1e-6), span/max(max(ys)-min(ys),1e-6), 1.6)
    mx=(max(xs)+min(xs))/2; my=(max(ys)+min(ys))/2; c=(lo+hi)/2
    f=lambda p:((p[0]-mx)*k+c,(p[1]-my)*k+c)
    out=[]
    for kind,a,g in items:
        if kind in ("path","rect"):
            g=[[("L",f(sg[1]),f(sg[2])) if sg[0]=="L" else ("C",[f(p) for p in sg[1]]) for sg in segs] for segs in g]
        else:
            cx,cy,rx,ry=g; cx,cy=f((cx,cy)); g=(cx,cy,rx*k,ry*k)
        out.append((kind,a,g))
    return out

def sketch(svg, name, ink="#1C1B19", red="#A84A2C", w=1.4, box=None):
    pen=Pen(zlib.crc32(name.encode()), w)
    for kind,a,g in _fit(svg, box):
        color=red if a.get("stroke")=="#A84A2C" else ink
        w=pen.w*1.15 if color==red else None
        if "data-w" in a: w=pen.w*float(a["data-w"])
        if "data-dash" in a:
            steps=[float(v) for v in a["data-dash"].split()]
            for segs in g:
                pts=[]
                for s in segs: pts+= [s[1],s[2]] if s[0]=="L" else s[1]
                pen.steps(pts,color,steps,w if "data-w" in a else None)
            continue
        dashed="stroke-dasharray" in a; filled=a.get("fill")=="currentColor"
        if kind in ("path","rect") and a.get("fill") in ("wash","dots","solid"):
            for segs in g:
                poly=[]
                for s in segs: poly+= [s[1],s[2]] if s[0]=="L" else s[1]
                {"wash":pen.wash,"dots":pen.dots,"solid":pen.solid}[a["fill"]](poly,color)
            if a.get("data-only")=="fill": continue
        if kind in ("path","rect"):
            subs=g
        else:
            cx,cy,rx,ry=g
            if filled and rx<2.5:   # a dot (draft 4): solid, the drawn radius plus half the pen
                pen.dot(cx,cy,rx+pen.w*0.5,color); continue
            if filled:
                pen.hatch([(cx+rx*math.cos(t*math.pi/16),cy+ry*math.sin(t*math.pi/16)) for t in range(32)],color)
            if dashed:
                pen.dashes([(cx+rx*math.cos(t*math.pi/20),cy+ry*math.sin(t*math.pi/20)) for t in range(41)],color); continue
            pen.ellipse(cx,cy,rx,ry,color,w); continue
        for segs in subs:
            if filled:
                poly=[]
                for s in segs: poly+= [s[1],s[2]] if s[0]=="L" else s[1]
                pen.hatch(poly,color)
                if a.get("data-only")=="fill": continue
            if dashed:
                pts=[]
                for s in segs: pts+= [s[1],s[2]] if s[0]=="L" else s[1]
                pen.dashes(pts,color); continue
            run=[]
            def flush():
                if run: pen.curve(run[:],color,w); run.clear()
            for s in segs:
                if s[0]=="L": flush(); pen.line(s[1],s[2],color,w)
                else: run.extend(s[1] if not run else s[1][1:])
            flush()
    return "".join(pen.paths)
