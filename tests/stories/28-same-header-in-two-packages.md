# Same header in two packages

<!-- fixture: github-libnes -->
<!-- fixture: github-nesutil -->

libnes and acme's nesutil both ship `nes/sys.inc`. Install and check warn and succeed.
The short path finds a stub that stops the build and shows both owner forms. Either
owner form reaches its header using the same search roots.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "nesutil": { "pak": "github:acme/nesutil@1" }
  }
}
```

```console
$ pak install
installed @acme/nesutil 1.0.0
installed @manybyte/libnes 0.2.1, profile unrom
warning: two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead
$ pak path --kind include
.paks/.short
.paks
$ for root in $(pak path --kind include); do if test -f "$root/nes/sys.inc"; then cat "$root/nes/sys.inc"; break; fi; done
.error "two packages have nes/sys.inc: replace your include with .include '@manybyte/libnes/nes/sys.inc' or .include '@acme/nesutil/nes/sys.inc'"
FAIL "two packages have nes/sys.inc: replace your include with INCLUDE \"@manybyte/libnes/nes/sys.inc\" or INCLUDE \"@acme/nesutil/nes/sys.inc\""
#error two packages have nes/sys.inc: replace your include with #include "@manybyte/libnes/nes/sys.inc" or #include "@acme/nesutil/nes/sys.inc"
$ for root in $(pak path --kind include); do if test -f "$root/@manybyte/libnes/nes/sys.inc"; then cat "$root/@manybyte/libnes/nes/sys.inc"; break; fi; done
; libnes 0.2.1 sys
$ cat .paks/@acme/nesutil/nes/sys.inc
; nesutil sys
$ for root in $(pak path --kind include); do if test -f "$root/nes/sys.h"; then cat "$root/nes/sys.h"; break; fi; done
/* libnes 0.2.1 sys */
$ pak check
warning: two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead
```
