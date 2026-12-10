import json,urllib.request
from pathlib import Path
from library_player import PlayerHost
from state import validate

ROOT=Path(__file__).resolve().parents[1]

def test_catalog_sources_and_playable_entries():
    data=json.loads((ROOT/'assets/hanroro/catalog.json').read_text())
    ids=[]
    for album in data['albums']:
        assert album['date'] and album['sourceUrl'].startswith('https://music.apple.com/')
        for track in album['tracks']:
            ids.append(track['id']);assert track['durationMs']>0
            if track['video']:assert len(track['video'])==11
    assert len(ids)==len(set(ids)) and len(ids)>=40
    assert 'hanroro' in validate({})['widgets']

def test_official_player_serves_only_valid_ids():
    host=PlayerHost()
    try:
        with urllib.request.urlopen(host.url('pNi9PjmbUrI')) as response:page=response.read().decode()
        assert 'https://www.youtube.com/iframe_api' in page and 'pNi9PjmbUrI' in page
        assert 'HANRORO_STATE:' in page and 'download' not in page
        import pytest
        with pytest.raises(ValueError):host.url('bad"/><script>')
    finally:host.close()


def test_library_playback_updates_music_widget_and_routes_controls(tmp_path):
    from backend import Bridge
    from state import Store
    b=Bridge(Store(tmp_path),ROOT/'assets');calls=[];b.hanroroControl.connect(lambda *a:calls.append(a))
    try:
        track=next(t for a in b.hanroroAlbums for t in a['tracks'] if t['video'])
        b.playHanroro(track['id']);assert b.hanroroPlayerUrl.startswith('http://127.0.0.1:')
        assert b.trackTitle==track['title'] and b.canPlayPause
        b.hanroroPlaybackState(json.dumps({'playing':True,'position':1000,'duration':200000}))
        assert b.playing and b.elapsed=='00:01' and b.progress==.005
        b.playPause();b.seek(.5);assert calls==[('toggle',0.),('seek',.5)]
        b.stopHanroro();assert not b.hanroroPlayerUrl
    finally:
        b.closeHanroro();b.update_prompt.close();b.updates.close();b.media.close();b.telemetry_link.close();b.features_controller.close();b.media_importer.close();b.wallpaper_cache.close();b.writer.close()
