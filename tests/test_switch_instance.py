from pathlib import Path
import ast
import switch_instance

def test_channel_is_same_as_main_instance_identity():
    import hashlib
    path=Path('profile')
    assert switch_instance.channel_name(path)=='hanroro-'+hashlib.sha256(str(path).encode()).hexdigest()[:16]

def test_launcher_bootstrap_script_is_bundled_and_utf8_is_explicit():
    root=Path(__file__).resolve().parents[1]
    assert (root/'switch_instance.py').is_file()
    source=(root/'distribution/launcher/launcher.c').read_text(encoding='utf-8')
    assert '-X utf8' in source and 'commandLine,&code' in source
    pack=(root/'distribution/package_runtime.py').read_text(encoding='utf-8')
    assert "CORE/'switch_instance.py'" in pack

def test_product_text_reads_explicitly_choose_encoding():
    root=Path(__file__).resolve().parents[1]
    for path in root.glob('*.py'):
        if path.name.startswith(('build_', 'windows_version_info')):continue
        tree=ast.parse(path.read_text(encoding='utf-8'))
        for node in ast.walk(tree):
            if isinstance(node,ast.Call) and isinstance(node.func,ast.Attribute) and node.func.attr=='read_text':
                assert node.args or any(k.arg=='encoding' for k in node.keywords),(path.name,node.lineno)

def test_matching_build_hands_off_without_starting_another_gui(monkeypatch):
    import sys
    monkeypatch.setattr(sys,'argv',['switch_instance.py','--data-dir','test-profile'])
    calls=[]
    def exchange(channel,command,reply=False):
        calls.append(command);return 'source' if command=='build-id' else ''
    monkeypatch.setattr(switch_instance,'exchange',exchange)
    assert switch_instance.main()==3 and calls==['build-id','show']

def test_busy_version_reply_never_quits_or_duplicates_existing_app(monkeypatch):
    import sys
    monkeypatch.setattr(sys,'argv',['switch_instance.py','--data-dir','test-profile'])
    calls=[]
    def exchange(channel,command,reply=False):calls.append(command);return ''
    monkeypatch.setattr(switch_instance,'exchange',exchange)
    assert switch_instance.main()==3 and calls==['build-id','show']
