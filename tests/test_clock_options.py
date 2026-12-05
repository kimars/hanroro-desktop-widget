from pathlib import Path
from PySide6.QtQml import QJSEngine
from state import validate,Store
ROOT=Path(__file__).resolve().parents[1]

def test_twelve_hour_formats_midnight_noon_seconds_and_loro(qt_application):
    engine=QJSEngine();source=(ROOT/'qml/ClockFormat.js').read_text().replace('.pragma library','');assert not engine.evaluate(source).isError()
    for hour,minute,second,mode,seconds,expected in [(0,0,0,'ampm',True,'AM 12:00:00'),(12,30,20,'ampm',True,'PM 12:30:20'),(13,30,20,'ampm',False,'PM 1:30'),(23,30,20,'korean',True,'11시 30분 20초'),(1,3,2,'korean',False,'1시 3분'),(11,11,20,'ampm',True,'로로시'),(23,11,59,'korean',True,'로로시')]:
        result=engine.evaluate(f"formatClock(new Date(2026,11,5,{hour},{minute},{second}),'{mode}',{str(seconds).lower()})")
        assert result.toString()==expected

def test_clock_options_survive_restart_and_reject_invalid_values(tmp_path):
    store=Store(tmp_path);store.data.update(clockFormat='korean',clockSeconds=True,clockTimeVisible=False,clockOutline=True,clockOutlineColor='#336699');store.save();data=Store(tmp_path).data
    assert (data['clockFormat'],data['clockSeconds'],data['clockTimeVisible'],data['clockOutline'],data['clockOutlineColor'])==('korean',True,False,True,'#336699')
    bad=validate({'clockFormat':'24h','clockSeconds':'yes','clockOutlineColor':'invalid'})
    assert bad['clockFormat']=='ampm' and not bad['clockSeconds'] and bad['clockOutlineColor']==''

def test_fill_render_has_no_letterbox_for_tall_and_wide_photos(tmp_path):
    from PySide6.QtGui import QImage,QColor
    from wallpaper import render_wallpaper
    for size in ((80,200),(300,80)):
        source=tmp_path/(str(size[0])+'.png');image=QImage(*size,QImage.Format_RGB32);image.fill(QColor('#c78a53'));image.save(str(source))
        result=QImage(str(render_wallpaper(source,tmp_path/'cache',size=(160,90),fit='fill')))
        assert (result.width(),result.height())==(160,90)
        assert all(result.pixelColor(x,y).name()=='#c78a53' for x,y in ((0,0),(159,0),(0,89),(159,89)))
