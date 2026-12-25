import math,re,os
R,C,K,G='#D7263D','#F7F1E5','#1B1B1B','#F2B544'
AQUI=os.path.dirname(os.path.abspath(__file__))
S=os.path.join(AQUI,'svg','') # cada cuadro sale como SVG; las tiras PNG son esos cuadros en fila
os.makedirs(S,exist_ok=True)
sen=lambda t,f=1,p=0: math.sin(2*math.pi*(f*t+p))
def pulso(t,c,a): # 0..1..0 alrededor de c
    d=abs((t-c+.5)%1-.5); return max(0,1-d/a)
E=f'stroke="{K}" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"'
F=f'stroke="{K}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round" fill="none"'
def g(tr,x): return f'<g transform="{tr}">{x}</g>'
def pez(cola,cuerpo=C,man=R):
    # mira a la derecha, centro 0,0
    return (f'<path d="M-9,0 Q-16,{-4+cola} -24,{-9+cola*1.6} Q-20,{cola*1.3} -24,{9+cola*1.6} Q-16,{4+cola} -9,0Z" fill="{man}" {E}/>'
     f'<path d="M2,-8 Q-3,-15 -8,-13 Q-6,-9 -5,-6Z M2,8 Q-3,15 -8,13 Q-6,9 -5,6Z" fill="{man}" {E}/>'
     f'<path d="M20,0 Q14,-10 2,-9 Q-8,-7 -13,{cola*.4} Q-8,7 2,9 Q14,10 20,0Z" fill="{cuerpo}" {E}/>'
     f'<path d="M12,-6.5 Q7,-9 3,-7.5 Q3,-1 8,0 Q13,-1 12,-6.5Z M-2,7 Q-7,6 -9,3 Q-5,-1 0,2Z" fill="{man}"/>'
     f'<circle cx="14" cy="-3.4" r="1.7" fill="{K}"/><circle cx="14" cy="3.4" r="1.7" fill="{K}"/>')
def koi(t):
    a=t*360; o=''
    for i in(0,1):
        an=a+180*i; x=32+15*math.cos(math.radians(an)); y=32+15*math.sin(math.radians(an))
        o+=g(f'translate({x} {y}) rotate({an+90}) scale(.98)',pez(5*sen(t,3,i*.5),*( (C,R) if i==0 else (R,C))))
    return o
def shiitake(t):
    b=abs(sen(t,1)); sq=1-.12*pulso(t,0,.12)-.12*pulso(t,.5,.12); y=-7*b
    ojo=.15 if pulso(t,.3,.05)>0 else 1
    e=''.join(f'<circle cx="{32+dx+3*sen(t,1,p)}" cy="{30-24*((t+p)%1)}" r="{2.2*(1-(t+p)%1)}" fill="{G}"/>' for dx,p in((-22,.1),(23,.45),(-17,.7),(19,.9)))
    c=(f'<path d="M22,34 Q20,54 24,57 Q32,61 40,57 Q44,54 42,34Z" fill="{C}" {E}/>'
     f'<path d="M5,35 Q6,9 32,8 Q58,9 59,35 Q58,40 50,39 Q32,35 14,39 Q6,40 5,35Z" fill="{R}" {E}/>'
     f'<path d="M20,17 l5,5 M25,17 l-5,5 M41,15 l5,5 M46,15 l-5,5 M31,25 l5,5 M36,25 l-5,5" stroke="{C}" stroke-width="3" stroke-linecap="round"/>'
     f'<ellipse cx="27.5" cy="45" rx="2" ry="{2.8*ojo}" fill="{K}"/><ellipse cx="36.5" cy="45" rx="2" ry="{2.8*ojo}" fill="{K}"/>'
     f'<path d="M29.5,50 q2.5,2.6 5,0" {F}/><circle cx="24.6" cy="49.5" r="1.8" fill="{R}" opacity=".6"/><circle cx="39.4" cy="49.5" r="1.8" fill="{R}" opacity=".6"/>')
    return e+g(f'translate(32 {60+y}) scale({2-sq} {sq}) translate(-32 -60)',c)
def gato(t):
    a=1-.42*max(0,sen(t,2)); gu=pulso(t,.62,.12)>.1
    o=g(f'translate(0 {39*(1-a)}) scale(1 {a})',f'<path d="M43,40 Q42,22 45,13 Q50,6 56,12 Q59,24 53,41Z" fill="{C}" {E}/><path d="M47,16 l1.5,4 M53,16 l-1,4" {F}/>')
    o+=(f'<path d="M12,60 Q8,42 18,38 L42,38 Q54,44 50,60Z" fill="{C}" {E}/>'
     f'<path d="M8,30 L9,8 L20,14 Q28,12 36,14 L47,8 L48,30 Q47,45 28,45 Q9,45 8,30Z" fill="{C}" {E}/>'
     f'<path d="M12,18 l1,-5 l4,3Z M44,18 l-1,-5 l-4,3Z" fill="{R}"/>')
    o+=(f'<path d="M15,28 q3.5,-5 7,0" {F}/>' if not gu else f'<path d="M15,26 l6,2.5 l-6,2" {F}/>')+f'<path d="M34,28 q3.5,-5 7,0" {F}/>'
    o+=(f'<path d="M26,32 h4 l-2,2.4Z" fill="{R}"/><path d="M28,34.5 q-3,4 -6,1.5 M28,34.5 q3,4 6,1.5" {F}/>'
     f'<path d="M13,44 Q28,51 43,44" stroke="{R}" stroke-width="5" fill="none"/><circle cx="28" cy="50" r="4.4" fill="{G}" {E}/>')
    return g('translate(1 1)',o)
def oni(t):
    f=.5+.5*sen(t,1); y=1.2*sen(t,2)
    o=(f'<path d="M15,22 Q5,14 9,3 Q19,7 24,17Z M49,22 Q59,14 55,3 Q45,7 40,17Z" fill="{C}" {E}/>'
     f'<path d="M10,30 Q12,14 32,14 Q52,14 54,30 Q55,50 40,58 Q32,62 24,58 Q9,50 10,30Z" fill="{R}" {E}/>'
     f'<circle cx="22" cy="35" r="{6+4*f}" fill="{G}" opacity="{.35*f}"/><circle cx="42" cy="35" r="{6+4*f}" fill="{G}" opacity="{.35*f}"/>'
     f'<path d="M14,25 L28,32 L26,25 Q20,20 14,25Z M50,25 L36,32 L38,25 Q44,20 50,25Z" fill="{K}"/>'
     f'<path d="M15,33 L28,37 Q22,42 16,38Z M49,33 L36,37 Q42,42 48,38Z" fill="{G if f>.35 else C}" stroke="{K}" stroke-width="1.6"/>'
     f'<path d="M29,42 q3,-3 6,0" {F}/><path d="M18,47 Q32,43 46,47 Q43,55 32,55 Q21,55 18,47Z" fill="{K}"/>'
     f'<path d="M21,46.5 l3,-6 l3,5.4Z M43,46.5 l-3,-6 l-3,5.4Z" fill="{C}" stroke="{K}" stroke-width="1.4"/><path d="M27,46 h10 v3 h-10Z" fill="{C}"/>')
    return g(f'translate(0 {y})',o)
def daruma(t):
    a=16*sen(t,1)*(1-.0*t)
    o=(f'<path d="M32,6 Q56,6 57,34 Q57,58 32,59 Q7,58 7,34 Q8,6 32,6Z" fill="{R}" {E}/>'
     f'<path d="M32,16 Q48,14 49,29 Q48,42 32,42 Q16,42 15,29 Q16,14 32,16Z" fill="{C}" {E}/>'
     f'<path d="M18,22 Q22,16 29,21 M46,22 Q42,16 35,21" stroke="{K}" stroke-width="4" stroke-linecap="round" fill="none"/>'
     f'<circle cx="24.5" cy="29" r="4.6" fill="#fff" stroke="{K}" stroke-width="2"/><circle cx="39.5" cy="29" r="4.6" fill="#fff" stroke="{K}" stroke-width="2"/>'
     f'<circle cx="{24.5+1.4*sen(t,1)}" cy="29" r="2.2" fill="{K}"/><circle cx="{39.5+1.4*sen(t,1)}" cy="29" r="2.2" fill="{K}"/>'
     f'<path d="M27,37 q5,-2.6 10,0" {F}/><path d="M32,46 v9 M26,49 q6,-3 12,0 M24,55 q8,-3 16,0" stroke="{G}" stroke-width="2.6" fill="none" stroke-linecap="round"/>')
    return g(f'rotate({a} 32 58)',g('translate(3.2 4) scale(.9)',o))
def kitsune(t):
    o=pulso(t,.25,.1); m=-9*pulso(t,.55,.07)-9*pulso(t,.72,.07); fl=4*sen(t,1)
    orej=lambda s,r: g(f'translate(32 0) scale({s} 1) rotate({r} -14 22)',f'<path d="M-23,30 L-24,3 L-6,16Z" fill="{C}" {E}/><path d="M-20,20 L-20,10 L-12,16Z" fill="{R}"/>')
    ojos=(f'<path d="M14,33 Q20,28 27,36 M50,33 Q44,28 37,36" {F}/>' if o>.1 else f'<path d="M13,31 Q21,28 27,36 Q18,38 13,31Z M51,31 Q43,28 37,36 Q46,38 51,31Z" fill="{K}"/><circle cx="21.5" cy="33.4" r="1.7" fill="{G}"/><circle cx="42.5" cy="33.4" r="1.7" fill="{G}"/>')
    c=(orej(1,m)+orej(-1,m)+f'<path d="M8,26 Q14,14 32,14 Q50,14 56,26 Q54,42 40,52 L32,60 L24,52 Q10,42 8,26Z" fill="{C}" {E}/>'
     f'<path d="M32,17 q-4,5 0,10 q4,-5 0,-10Z M10,40 l9,2 M12,46 l8,0 M54,40 l-9,2 M52,46 l-8,0" fill="{R}" stroke="{R}" stroke-width="2.6" stroke-linecap="round"/>'
     f'<path d="M12,26 Q19,21 27,28 M52,26 Q45,21 37,28" stroke="{R}" stroke-width="2.6" fill="none" stroke-linecap="round"/>'+ojos+
     f'<path d="M29.5,52 h5 l-2.5,3.4Z" fill="{K}"/>')
    return g(f'rotate({fl} 32 60)',c)
def ramen(t):
    v=''
    for x,p in((20,0),(32,.33),(44,.66)):
        u=(t+p)%1; y=26-20*u
        v+=f'<path d="M{x},{y} q{4*sen(t,1,p)},-4 0,-8 q{-4*sen(t,1,p)},-4 0,-7" stroke="{C}" stroke-width="5.4" fill="none" stroke-linecap="round" opacity="{math.sin(math.pi*u)}"/><path d="M{x},{y} q{4*sen(t,1,p)},-4 0,-8 q{-4*sen(t,1,p)},-4 0,-7" stroke="#B3AA9C" stroke-width="2.6" fill="none" stroke-linecap="round" opacity="{math.sin(math.pi*u)}"/>'
    rot=t*360
    n=''.join(f'{"L" if i else "M"}{(7 if i%2 else 5.4)*math.cos(i*math.pi/8):.2f},{(7 if i%2 else 5.4)*math.sin(i*math.pi/8):.2f} ' for i in range(16))+'Z'
    return (v+f'<path d="M48,30 L62,8 M53,31 L64,14" stroke="{K}" stroke-width="5.6" stroke-linecap="round"/><path d="M48,30 L62,8 M53,31 L64,14" stroke="{G}" stroke-width="2.6" stroke-linecap="round"/>'
     f'<path d="M7,33 Q32,20 57,33Z" fill="{G}" {E}/><path d="M13,31 q4,-5 8,-1 q4,-5 8,-1 q4,-5 8,0" stroke="{C}" stroke-width="3" fill="none" stroke-linecap="round"/>'
     +g(f'translate(24 28) rotate({rot})',f'<path d="{n}" fill="{C}" stroke="{K}" stroke-width="2"/><path d="M-2.4,0 a2.4,2.4 0 1 1 2.4,2.4" stroke="{R}" stroke-width="2" fill="none"/>')+
     f'<path d="M4,33 H60 Q59,50 45,56 V60 H19 V56 Q5,50 4,33Z" fill="{R}" {E}/><path d="M12,41 h7 v5 h-4 M27,41 h7 v5 h-4 M42,41 h7 v5 h-4" stroke="{C}" stroke-width="2.6" fill="none"/>')
def sakura(t):
    p=''.join(g(f'rotate({72*i})',f'<path d="M0,-3 Q-15,-12 -8,-26 L0,-21 L8,-26 Q15,-12 0,-3Z" fill="{["#F7A8B8","#F48FA5"][i%2] if i<4 else "#F7A8B8"}" {E}/>') for i in range(5))
    p+=''.join(g(f'rotate({72*i+36})',f'<path d="M0,-3 V-10" stroke="{R}" stroke-width="2.2"/><circle cy="-11" r="1.9" fill="{G}"/>') for i in range(5))+f'<circle r="4" fill="{R}"/>'
    s=1+.07*sen(t,1)
    ca=''
    for x,q in((8,0),(56,.5)):
        u=(t+q)%1; ca+=g(f'translate({x+5*sen(t,2,q)} {2+60*u}) rotate({360*u})',f'<path d="M0,-5 Q-5,0 0,5 Q5,0 0,-5Z" fill="#F7A8B8" stroke="{K}" stroke-width="1.6" opacity="{min(1,4*math.sin(math.pi*u))}"/>')
    return ca+g(f'translate(32 33) rotate({72*t}) scale({s})',p)
def onibi(t):
    a,b,c=sen(t,2),sen(t,3,.2),sen(t,1)
    j=.15 if pulso(t,.5,.05)>0 else 1
    return g(f'translate(0 {2*c})',f'<path d="M{32+5*a},3 Q{44+2*b},14 48,25 Q{53+2*a},20 {52+2*b},14 Q62,32 55,45 Q48,60 32,60 Q16,60 9,45 Q2,30 {13+2*b},17 Q{14+a},25 19,27 Q{20+2*b},14 {32+5*a},3Z" fill="{R}" {E}/>'
     f'<path d="M{33-3*a},21 Q45,33 45,43 Q44,55 32,55 Q20,55 19,43 Q{20+a},34 {27+b},33 Q{28+b},28 {33-3*a},21Z" fill="{G}"/>'
     f'<path d="M{32+2*b},36 Q39,42 38,47 Q37,53 32,53 Q26,53 26,47 Q26,42 {32+2*b},36Z" fill="{C}"/>'
     f'<ellipse cx="25.5" cy="44" rx="2.5" ry="{3.5*j}" fill="{K}"/><ellipse cx="38.5" cy="44" rx="2.5" ry="{3.5*j}" fill="{K}"/><path d="M29,49 q3,3.4 6,0" {F}/>')
def ola(t):
    d=3*sen(t,1); u=t
    def tira(y,am,ve,col,off):
        pts=[(x,y+am*math.sin(2*math.pi*(x/32+ve*t+off))) for x in range(0,65,4)]
        return f'<path d="M0,64 '+' '.join(f'L{x},{v:.2f}' for x,v in pts)+f' L64,64Z" fill="{col}" stroke="{K}" stroke-width="2.6"/>'
    cresta=(f'<path d="M2,62 Q2,24 26,12 Q46,5 55,20 Q59,30 50,34 Q52,26 45,24 Q34,22 32,36 Q31,50 44,62Z" fill="#2F5D8A" {E}/>'
     f'<path d="M12,56 Q12,32 28,22 M21,58 Q20,40 28,30" stroke="{C}" stroke-width="2.6" fill="none" stroke-linecap="round"/>'
     f'<path d="M22,14 Q30,5 41,8 Q53,9 57,20 Q60,27 54,33 Q55,28 51,27 Q50,33 45,31 Q47,25 42,22 Q38,25 35,21 Q31,18 26,20 Q24,17 22,14Z" fill="{C}" {E}/>')
    return ('<defs><clipPath id="c"><circle cx="32" cy="32" r="29"/></clipPath></defs><g clip-path="url(#c)">'+f'<rect width="64" height="64" fill="{C}"/><circle cx="47" cy="{44+1.5*sen(t,1,.25)}" r="10" fill="{R}"/>'
     +g(f'translate({d} {-1.6*sen(t,1,.25)})',cresta)+tira(52,2.4,-1,'#3F78AD',0)+tira(57,2,1,'#2F5D8A',.4)+f'</g><circle cx="32" cy="32" r="29" fill="none" stroke="{K}" stroke-width="3"/>')
def onigiri(t):
    y=-6*abs(sen(t,1)); a=7*sen(t,1); j=.15 if pulso(t,.75,.05)>0 else 1
    o=(f'<path d="M32,6 Q38,6 42,13 L57,43 Q62,57 48,58 H16 Q2,57 7,43 L22,13 Q26,6 32,6Z" fill="{C}" {E}/><path d="M20,42 H44 V58 H20Z" fill="{K}"/><path d="M23,45 h18" stroke="#3a3a3a" stroke-width="1.6"/>'
     f'<ellipse cx="24.5" cy="31" rx="2.4" ry="{3.2*j}" fill="{K}"/><ellipse cx="39.5" cy="31" rx="2.4" ry="{3.2*j}" fill="{K}"/><path d="M28.5,34.5 q3.5,4 7,0" {F}/><circle cx="19" cy="36" r="2.6" fill="{R}" opacity=".7"/><circle cx="45" cy="36" r="2.6" fill="{R}" opacity=".7"/>')
    return g(f'translate(0 {y+1}) rotate({a} 32 58)',o)
def farol(t):
    a=10*sen(t,1); f=.5+.3*sen(t,3)+.2*sen(t,5)
    o=(f'<path d="M32,0 V9" stroke="{K}" stroke-width="3"/>'
     f'<path d="M16,14 Q6,31 16,48 H48 Q58,31 48,14Z" fill="{R}" {E}/><ellipse cx="32" cy="32" rx="{11+3*f}" ry="{12+2*f}" fill="{G}" opacity="{.25+.5*f}"/>'
     f'<path d="M12,22 H52 M10.6,31 H53.4 M12,40 H52" stroke="{K}" stroke-width="1.6" opacity=".55"/>'
     f'<path d="M32,20 V43 M24,27 H40 M26,36 Q32,31 38,36" stroke="{K}" stroke-width="3.6" fill="none" stroke-linecap="round"/>'
     f'<rect x="17" y="8" width="30" height="7" rx="2" fill="{K}" stroke="{C}" stroke-width="1.4"/><rect x="17" y="47" width="30" height="7" rx="2" fill="{K}" stroke="{C}" stroke-width="1.4"/><path d="M32,54 V63" stroke="{G}" stroke-width="4" stroke-linecap="round"/>')
    return g(f'rotate({a} 32 0)',o)
N=24
todos=dict(koi=koi,shiitake=shiitake,gato=gato,oni=oni,daruma=daruma,kitsune=kitsune,ramen=ramen,sakura=sakura,onibi=onibi,ola=ola,onigiri=onigiri,farol=farol)
for n,f in todos.items():
    for i in range(N): open(f'{S}{n}-{i}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">{g("translate(1.5 1.5) scale(.953)",f(i/N))}</svg>')
# sello oficial, sin los metadatos
s=open(os.path.join(AQUI,'sello-shitakoi.svg'),encoding='utf-8').read()
s=re.sub(r'<metadata>.*?</metadata>','',s,flags=re.S); dentro=re.search(r'<g transform="rotate\(-4 100 100\)">(.*)</g>',s,re.S).group(1)
dentro=dentro.replace('</svg>','')
caja='viewBox="16 16 168 168" width="168" height="168"'
open(S+'sello-0.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" {caja}><g transform="rotate(-4 100 100)">{dentro}</g></svg>')
# vivo: tinta gastada en el borde y koi en linea crema recorriendo el marco
def lugar(u):
    x0,y0,x1,y1,r=56,32,144,168,14
    seg=[('l',x0+r,y0,x1-r,y0),('a',x1-r,y0+r,-90),('l',x1,y0+r,x1,y1-r),('a',x1-r,y1-r,0),('l',x1-r,y1,x0+r,y1),('a',x0+r,y1-r,90),('l',x0,y1-r,x0,y0+r),('a',x0+r,y0+r,180)]
    L=[abs(q[3]-q[1])+abs(q[4]-q[2]) if q[0]=='l' else math.pi*r/2 for q in seg]; d=u%1*sum(L)
    for q,l in zip(seg,L):
        if d<=l:
            k=d/l
            if q[0]=='l': return q[1]+(q[3]-q[1])*k,q[2]+(q[4]-q[2])*k,math.degrees(math.atan2(q[4]-q[2],q[3]-q[1]))
            a=q[3]+90*k; return q[1]+r*math.cos(math.radians(a)),q[2]+r*math.sin(math.radians(a)),a+90
        d-=l
    return seg[0][1],seg[0][2],0
M=48
import random
random.seed(11)
# Fallas de tinta: mordidas chicas sobre el borde de afuera y pocas motas; el marco y los kanji quedan enteros.
def afuera(u):
    p=u%1*4; k=p%1
    return [(58+84*k,22),(154,34+132*k),(142-84*k,178),(46,166-132*k)][int(p)]
def mota(x,y,r):
    n=7; q=[(x+r*random.uniform(.6,1.3)*math.cos(j*2*math.pi/n),y+r*random.uniform(.6,1.3)*math.sin(j*2*math.pi/n)) for j in range(n)]
    return '<path d="M'+' L'.join(f'{a:.1f},{b:.1f}' for a,b in q)+'Z" fill="#000"/>'
fallas=''.join(mota(*afuera(random.random()),random.uniform(1,3.1)) for _ in range(62))
for _ in range(34):
    x,y=afuera(random.random()); d=random.uniform(3,7); L=math.hypot(100-x,100-y); fallas+=mota(x+(100-x)*d/L,y+(100-y)*d/L,random.uniform(.5,1.3))
fallas+=''.join(mota(random.uniform(62,138),random.uniform(38,162),random.uniform(.5,1.1)) for _ in range(22))
for i in range(M):
    x,y,a=lugar(i/M); w=3*sen(i/M,8)
    p=(f'M15,0 Q9,-6.5 0,-6 Q-7,-4 -11,{w*.5} Q-7,4 0,6 Q9,6.5 15,0Z M-11,{w*.5} Q-15,{-3+w} -20,{-6+w*1.5} M-11,{w*.5} Q-15,{3+w} -20,{6+w*1.5} M2,-6 l-4,-4 M2,6 l-4,4')
    k=f'<g transform="translate({x} {y}) rotate({a})"><path d="{p}" fill="{R}" stroke="{C}" stroke-width="2.6" stroke-linejoin="round" stroke-linecap="round"/><circle cx="9.5" cy="-1.6" r="1.3" fill="{C}"/></g>'
    fondo,resto=dentro.split('/>',1)
    marco,kanji=resto.split('/>',1)
    m='<mask id="tinta" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="200"><rect width="200" height="200" fill="#fff"/>'+fallas+'</mask>'
    h=f'<mask id="hueco" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="200"><rect width="200" height="200" fill="#fff"/><g transform="translate({x} {y}) rotate({a})"><ellipse cx="-2" rx="23" ry="8" fill="#000"/></g></mask>'
    open(f'{S}sello-vivo-{i}.svg','w').write(f'<svg xmlns="http://www.w3.org/2000/svg" {caja}><defs>{m}{h}</defs><g transform="rotate(-4 100 100)"><g mask="url(#tinta)">{fondo}/></g><g mask="url(#hueco)">{marco}/></g>{kanji}{k}</g></svg>')
