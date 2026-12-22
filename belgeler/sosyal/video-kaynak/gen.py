import json, subprocess, wave, os, sys
# Kullanım: VOICE=tr_TR-dfki-medium.onnx python3 gen.py  (piper-tts gerekir), sonra:
# npx remotion render WestVideo build/<ad>.mp4 --props=build/<ad>.json
S=os.path.dirname(os.path.abspath(__file__)); P=S+'/public'
os.makedirs(S+'/build',exist_ok=True)
os.makedirs(P+'/vo',exist_ok=True)
FULL=[0,0,1600,1000]
def sc(cap, say=None, img=None, a=None, b=None, click=None, **kw):
    d=dict(cap=cap, say=say or cap, img=img, a=a or FULL, b=b or a or FULL, click=click); d.update(kw); return d
out=dict(sc('Link biyografide.', kind='outro'))
def outro(cap='Link biyografide.'): return sc(cap, kind='outro')
MENU=[0,0,960,540]
V={
'01-west-client-1-0':[
 sc('Modlu Minecraft hâlâ *eziyet* mi? Artık değil.','Modlu maynkraft hâlâ eziyet mi? Artık değil.','s/k-lib.png',FULL,[300,100,1000,620],kind='hook'),
 sc('West Client *1.0* çıktı!','Vest klaynt bir nokta sıfır çıktı!',kind='title',title='1.0 çıktı'),
 sc('Tamamen *Türkçe.*',None,'s/k-lib.png',[0,0,1600,1000],[300,60,900,560]),
 sc('Modları *tek tıkla* ekle.',None,'s/k-browse.png',[560,40,1040,640],[860,200,700,300],[1420,314]),
 sc('Kasmanın *nedenini* kendisi bulsun.',None,'s/k-stut.png',[360,240,880,520],[520,320,560,360],[980,460]),
 sc('Reklamsız. Ücretsiz. *Açık kaynak.*',kind='list',items=['Reklamsız','Ücretsiz','Açık kaynak']),
 outro()],
'02-kurulum':[
 sc('Modlu Minecraft kurmak *altı adım.* İzle.','Modlu maynkraft kurmak altı adım. İzle.','s/k-inst.png',FULL,[320,60,1200,720],kind='hook'),
 sc('*Microsoft* hesabınla giriş yap.','Maykrosoft hesabınla giriş yap.','s/k-lib.png',[700,0,900,560],[1220,0,380,240],[1380,23],step=1),
 sc('Yeni *paket* oluştur.',None,'s/k-lib.png',[560,40,1040,640],[1060,40,540,340],[1424,120],step=2),
 sc('*Sürümünü* seç.',None,'s/k-new.png',[470,260,660,480],[560,400,500,320],[690,566],step=3),
 sc("*Keşfet*'ten modu bul.",'Keşfetten modu bul.','s/k-browse.png',FULL,[560,40,1000,600],step=4),
 sc("*Ekle*'ye bas.",'Ekleye bas.','s/k-browse.png',[860,180,700,320],[1140,220,420,220],[1420,314],step=5),
 sc("*Oyna*'ya bas. Bitti!",'Oynaya bas. Bitti!','s/k-inst.png',[560,60,980,600],[1040,120,480,300],[1300,190],step=6),
 outro()],
'03-surum-kilidi':[
 sc('Mod güncellendi, dünyan *bozuldu.* Yaşadın mı?',None,'s/k-mods.png',FULL,[320,560,1200,420],kind='hook'),
 sc('Çözüm: *sürüm kilidi.*',kind='title',title='Sürüm kilidi'),
 sc('Modu seç, *kilide bas.*',None,'s/k-mods.png',[340,600,1180,380],[760,620,760,260],[1290,724]),
 sc('Artık *güncelleme* önermez.',None,'s/k-lock.png',[340,620,1180,260],[340,600,900,200]),
 sc('Paketin *olduğu gibi* kalır.',None,'s/k-lock.png',[340,560,1180,420],FULL),
 outro('*Klasik sürümde.* Link biyografide.')],
'04-komut-paleti':[
 sc('Menü aramak *bitti.*',None,'s/k-lib.png',FULL,[300,60,900,560],kind='hook'),
 sc('*Kontrol K.*','Kontrol ka.','s/k-pal.png',[280,80,1040,660],[460,110,680,430],keys=['Ctrl','K']),
 sc('Paket *aç.*',None,'s/k-pal.png',[460,110,680,430],[480,160,640,200],[580,226]),
 sc('Ayar *bul.*',None,'s/k-pal.png',[480,160,640,200],[470,100,660,120],[800,146]),
 sc('Sayfaya *git.*',None,'s/k-pal.png',[470,100,660,120],[470,320,660,340],[620,458]),
 sc('Hepsi *tek kutuda.*',None,'s/k-pal.png',[470,320,660,340],[440,100,720,580]),
 outro()],
'05-takilma-bulucu':[
 sc('Oyunun neden *kasıyor?*',None,'s/k-perf.png',FULL,[320,240,1200,400],kind='hook'),
 sc('West Client takılmanın *nedenini* buluyor.','Vest klaynt takılmanın nedenini buluyor.','s/k-stut.png',FULL,[520,320,560,360]),
 sc('Bellek mi, çakışan mod mu, *shader* mı?','Bellek mi, çakışan mod mu, şeydır mı?','s/k-stut.png',[520,380,560,300],[520,460,560,300]),
 sc('Bulsun, *tek tıkla* düzeltsin.',None,'s/k-stut.png',[520,380,560,300],[660,340,520,300],[980,460]),
 sc('Paket sayfasında: *Nedenini bul.*',None,'s/k-perf.png',[320,260,1200,340],[1000,300,520,180],[1420,374]),
 outro()],
'06-f2-menu':[
 sc('Oyundayken *ayar* mı lazım?',None,'s/menu.png',MENU,[180,0,600,380],kind='hook'),
 sc("*F2*'ye bas.",'Ef ikiye bas.',kind='keys',keys=['F2']),
 sc('*West menüsü* açılır.','Vest menüsü açılır.','s/menu.png',[120,60,720,420],MENU),
 sc('*Ayarların* elinin altında.',None,'s/menu.png',MENU,[200,80,520,300],[372,202]),
 sc("*Launcher*'a dönme.",'Lançıra dönme.','s/menu.png',[200,80,520,300],MENU),
 outro()],
}
for name,scenes in V.items():
    for i,s in enumerate(scenes):
        rel=f'vo/{name}-{i}.wav'
        say=s['say'].replace('*','')
        subprocess.run(['piper','-m',os.environ['VOICE'],'--length-scale','0.86','--sentence-silence','0.1','-f',P+'/'+rel],input=say,text=True,check=True,capture_output=True)
        with wave.open(P+'/'+rel) as w: sec=w.getnframes()/w.getframerate()
        s['vo']=rel
        s['frames']=max(int((sec+0.3)*30), 105 if s.get('kind')=='outro' else 51)
    json.dump({'scenes':scenes,'iw':960 if name.startswith('06') else 1600,'ih':540 if name.startswith('06') else 1000},open(f'{S}/build/{name}.json','w'),ensure_ascii=False)
    print(name, round(sum(s['frames'] for s in scenes)/30,1),'sn')
