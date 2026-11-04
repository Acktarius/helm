#!/usr/bin/env python3
"""Linux PTY acceptance using Helm's existing terminal transport and cell decoder.

Uses a prebuilt Linux binary; performs no build and changes no ambient user store.
"""
import argparse
import datetime
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import tomllib

sys.dont_write_bytecode = True
REPO = Path(__file__).resolve().parents[4]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def path_of(record):
    return Path('/', *(part['value'] for part in record['path']['segments']))


def rank(record):
    # Core's seven-day decay and native path tie breaker; fixtures use Text segments.
    today = datetime.datetime.now(datetime.timezone.utc).date()
    day = record['last_visit']
    visits = record['visits']
    segments = record['path']['segments']
    path_key = len(segments).to_bytes(8, 'big')
    for part in segments:
        value = part['value'].encode()
        path_key += b'\x01' + len(value).to_bytes(8, 'big') + value
    return (-visits * 2 ** (-max(0, (today - day).days) / 7), -day.toordinal(), -visits, path_key)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True, help='Freshly built Linux helm-tui')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if sys.platform != 'linux':
        parser.exit(0, 'SKIP: the existing Helm PTY transport requires Linux (fcntl/pty/termios).\n')
    binary = args.binary.resolve()
    assert binary.is_file() and os.access(binary, os.X_OK), binary
    args.output.mkdir(parents=True, exist_ok=True)
    helper_path = REPO / 'design/workspace-refresh/evidence/favorite-places/tui-native/acceptance.py'
    helpers = load('existing_place_cells', helper_path)
    transport = helpers.load_transport()
    Tui = helpers.tui_class(transport)
    Screen = helpers.styled_screen_class(transport)
    result = {
        'ok': False, 'platform': sys.platform,
        'binary': str(binary), 'binarySha256': helpers.sha(binary),
        'runnerSha256': helpers.sha(Path(__file__)),
        'transportSha256': helpers.sha(Path(transport.__file__)),
        'cellsHelperSha256': helpers.sha(helper_path), 'steps': [],
    }
    original = os.environ.copy()
    process = None
    label = ''

    def capture(name):
        process.drain(.1)
        (args.output / (name + '.txt')).write_text(process.screen.text(), encoding='utf-8')
        (args.output / (name + '.ansi')).write_bytes(process.raw)

    def wait(description, predicate):
        process.wait_screen(description, predicate)
        result['steps'].append(description)

    def send(data):
        process.send(data)
        process.drain(.15)

    def close():
        nonlocal process
        process.quit_cleanly()
        capture(label + '-exit')
        process.close_fd()
        process = None

    # Production excludes /tmp. Use a private directory under the real home so
    # actual visits remain eligible without changing any production classifier.
    with tempfile.TemporaryDirectory(prefix='helm-suggestions-pty-', dir=Path.home()) as private:
        base = Path(private)
        root, stores, queue = (base / name for name in ('root', 'stores', 'queue'))
        for path in (root, stores, queue):
            path.mkdir()
        learned = [root / name for name in ('alpha', 'beta')]
        for folder in learned:
            folder.mkdir()
            (folder / (folder.name + '-proof.txt')).write_text(folder.name)
        (root / 'browse-proof.txt').write_text('browse')
        store = stores / 'folder-suggestions.toml'
        settings = stores / 'settings.toml'
        settings.write_text('version = 1\n[navigation]\nfolder_suggestions = true\n')
        os.environ.update({
            'HELM_FOLDER_SUGGESTIONS_FILE': str(store),
            'HELM_HOTLIST_FILE': str(stores / 'hotlist.toml'),
            'HELM_KEYMAP_FILE': str(stores / 'keymap.toml'),
            'HELM_CONNECTIONS_FILE': str(stores / 'connections.toml'),
            'HELM_SAVED_SEARCHES_FILE': str(stores / 'searches.json'),
        })
        os.environ.pop('HELM_SUGGESTIONS_TRACE', None)

        def start(name):
            nonlocal process, label
            label = name
            process = Tui(binary, root, queue, settings)
            process.screen = Screen(process.rows, process.cols)
            process.resize(40, 180)
            wait(name + ': browsing works', lambda text: 'browse-proof.txt' in text)

        def persisted():
            with store.open('rb') as stream:
                return tomllib.load(stream).get('folder', [])

        try:
            start('visit')
            for folder in learned:
                send(b'\x04')
                wait('picker opens for ' + folder.name, lambda text: 'Favorites  Source: All' in text)
                send(str(folder).encode())
                send(b'\r')
                wait('visited ' + folder.name, lambda text, name=folder.name:
                     name + '-proof.txt' in text and 'Favorites  Source:' not in text)
            close()
            before = persisted()
            assert set(learned).issubset({path_of(row) for row in before}), before
            (args.output / 'before-forget.toml').write_bytes(store.read_bytes())
            expected = [path_of(row).name for row in sorted(before, key=rank)]

            start('restart')
            send(b'\x04')
            wait('restart shows Suggested', lambda text: 'Suggested · learned on this device' in text)
            capture('restart-picker')
            rows = [line for line in process.screen.text().splitlines()
                    if line.startswith('Id:') and '  Suggested' in line]
            assert [line.split('  Suggested')[0].split(' ', 1)[1] for line in rows] == expected, (rows, expected)
            forgotten = learned[1]
            for _ in range(len(before) + 1):
                selected = helpers.Panes(process.screen).reversed_row()
                if selected and ' beta  Suggested' in selected:
                    break
                send(b'\x1b[B')
            else:
                raise AssertionError('beta suggestion could not be selected')
            send(b'\x1b[21;2~')  # Shift+F10, decoded by the real crossterm input loop.
            wait('row action prompt', lambda text: 'Suggested: beta — f Forget' in text)
            capture('forget-prompt')
            send(b'f')
            wait('forget confirmed', lambda text: 'Forgot suggestion beta.' in text)
            assert forgotten not in {path_of(row) for row in persisted()}
            assert ' beta  Suggested' not in process.screen.text()
            send(b'\r')
            assert 'Favorites  Source: All' in process.screen.text(), 'Enter must stay inert after Forget'
            capture('forgotten')
            (args.output / 'after-forget.toml').write_bytes(store.read_bytes())
            send(b'\x1b')
            # A lone ESC followed at once by `q` reaches crossterm as Alt+q, so
            # wait for the picker to close before quitting.
            wait('picker closed', lambda text: 'Favorites  Source:' not in text and 'browse-proof.txt' in text)
            close()
            assert forgotten not in {path_of(row) for row in persisted()}

            store.write_text('malformed [', encoding='utf-8')
            start('corrupt')
            wait('corruption diagnostic', lambda text: 'Recovered corrupt folder suggestions' in text)
            backup = stores / 'folder-suggestions.corrupt.toml'
            assert backup.read_text() == 'malformed ['
            assert str(backup) in process.screen.text()
            # A successful open proves browsing beyond the initial startup frame.
            send(b'\x04')
            wait('picker after recovery', lambda text: 'Favorites  Source: All' in text)
            send(str(learned[0]).encode())
            send(b'\r')
            wait('browse after recovery', lambda text: 'alpha-proof.txt' in text and 'Favorites  Source:' not in text)
            capture('corrupt-browsing')
            close()
            result.update(ok=True, rankedFolders=expected, forgotten=str(forgotten),
                          persistedAfterForget=True, corruptBackup='folder-suggestions.corrupt.toml')
        except BaseException as error:
            result['error'] = repr(error)
            if process is not None:
                capture('failure')
            raise
        finally:
            if process is not None:
                process.cleanup_after_failure()
                process.close_fd()
            os.environ.clear()
            os.environ.update(original)
            (args.output / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
    print('FOLDER_SUGGESTIONS_TUI_ACCEPTANCE_OK')


if __name__ == '__main__':
    main()
