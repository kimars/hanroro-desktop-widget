"""Cooperative, per-profile handoff. Never terminates unrelated Python processes."""
import argparse,hashlib,sys,time
from pathlib import Path
from PySide6.QtCore import QCoreApplication,QStandardPaths
from PySide6.QtNetwork import QLocalSocket

def channel_name(directory):return 'hanroro-'+hashlib.sha256(str(directory).encode()).hexdigest()[:16]
def exchange(channel,command,reply=False):
    socket=QLocalSocket();socket.connectToServer(channel)
    if not socket.waitForConnected(350):return None
    socket.write(command.encode('ascii'));socket.waitForBytesWritten(500)
    answer=''
    if reply and socket.waitForReadyRead(1800):answer=bytes(socket.readAll()).decode('ascii','replace')
    socket.disconnectFromServer();return answer

def main():
    parser=argparse.ArgumentParser(add_help=False);parser.add_argument('--data-dir');args,_=parser.parse_known_args()
    app=QCoreApplication.instance() or QCoreApplication(sys.argv);app.setOrganizationName('Mars');app.setApplicationName('HanroroDesktop')
    directory=Path(args.data_dir) if args.data_dir else Path(QStandardPaths.writableLocation(QStandardPaths.AppLocalDataLocation));channel=channel_name(directory)
    try:
        from portable_build import BUILD_ID
    except ImportError:BUILD_ID='source'
    existing=exchange(channel,'build-id',True)
    if existing is None:return 0
    if existing==BUILD_ID:
        return 3 if exchange(channel,'show') is not None else 2
    if not existing:
        # A busy existing GUI may not answer the version probe immediately.
        # Do not start another GUI (or stop it) just because the reply is late.
        return 3 if exchange(channel,'show') is not None else 2
    if exchange(channel,'quit') is None:return 0
    until=time.monotonic()+12
    while time.monotonic()<until:
        socket=QLocalSocket();socket.connectToServer(channel)
        if not socket.waitForConnected(100):return 0
        socket.disconnectFromServer();app.processEvents();time.sleep(.1)
    return 2
if __name__=='__main__':sys.exit(main())
