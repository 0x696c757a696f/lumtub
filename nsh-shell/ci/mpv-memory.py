"""What libmpv alone holds while it plays a file and once its cache is let go."""
import ctypes as C
import json
import sys
import time
from ctypes import wintypes

mpv = C.CDLL(sys.argv[1])
mpv.mpv_create.restype = C.c_void_p
mpv.mpv_get_property_string.restype = C.c_void_p
P, S = C.c_void_p, C.c_char_p
for name, kinds in {
    'mpv_initialize': [P],
    'mpv_set_option_string': [P, S, S],
    'mpv_set_property_string': [P, S, S],
    'mpv_get_property_string': [P, S],
    'mpv_command': [P, C.POINTER(S)],
    'mpv_terminate_destroy': [P],
}.items():
    getattr(mpv, name).argtypes = kinds


class Counters(C.Structure):
    _fields_ = [('cb', wintypes.DWORD), ('faults', wintypes.DWORD)] + [
        (n, C.c_size_t) for n in ('peak', 'resident', 'a', 'b', 'c', 'd', 'page', 'peakpage')
    ]


kernel = C.WinDLL('kernel32')
kernel.GetCurrentProcess.restype = wintypes.HANDLE
kernel.K32GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, C.POINTER(Counters), wintypes.DWORD]


def note(title, h=None):
    counters = Counters(cb=C.sizeof(Counters))
    kernel.K32GetProcessMemoryInfo(kernel.GetCurrentProcess(), C.byref(counters), counters.cb)
    cache = json.loads(get(h, 'demuxer-cache-state') or '{}').get('total-bytes', 0) if h else 0
    print(f'LIBMPV {title}: working set {counters.resident >> 20} MiB, private {counters.page >> 20} MiB, cache {cache >> 20} MiB', flush=True)


def get(h, name):
    at = mpv.mpv_get_property_string(h, name.encode())
    return C.string_at(at).decode() if at else None


def command(h, *args):
    return mpv.mpv_command(h, (S * (len(args) + 1))(*[a.encode() for a in args], None))


def run(title, file, options):
    h = mpv.mpv_create()
    base = {'cache': 'yes', 'demuxer-max-bytes': '100MiB', 'demuxer-max-back-bytes': '25MiB', 'cache-secs': '60',
            'keep-open': 'yes', 'demuxer-donate-buffer': 'no', 'ao': 'null', 'config': 'no'}
    for name, value in {**base, **options}.items():
        if mpv.mpv_set_option_string(h, name.encode(), value.encode()):
            print('refused', name)
    mpv.mpv_initialize(h)
    note(f'{title} started', h)
    command(h, 'loadfile', file)
    time.sleep(10)
    note(f'{title} playing', h)
    mpv.mpv_set_property_string(h, b'pause', b'yes')
    for name, value in {'demuxer-max-bytes': '24MiB', 'demuxer-max-back-bytes': '4MiB', 'cache-secs': '30'}.items():
        mpv.mpv_set_property_string(h, name.encode(), value.encode())
    at = get(h, 'time-pos')
    command(h, 'drop-buffers')
    command(h, 'seek', at, 'absolute+exact')
    time.sleep(4)
    note(f'{title} parked', h)
    mpv.mpv_terminate_destroy(h)
    note(f'{title} closed')


note('loaded')
big = sys.argv[3]
video = sys.argv[2]
run('big file, no output', big, {'vo': 'null', 'hwdec': 'no'})
run('no output', video, {'vo': 'null', 'hwdec': 'no'})
run('drawn', video, {'vo': 'gpu-next', 'gpu-context': 'd3d11', 'd3d11-output-mode': 'composition', 'd3d11-composition-size': '1280x720', 'hwdec': 'no'})
run('drawn, few threads', video, {'vo': 'gpu-next', 'gpu-context': 'd3d11', 'd3d11-output-mode': 'composition', 'd3d11-composition-size': '1280x720', 'hwdec': 'no', 'vd-lavc-threads': '2'})
