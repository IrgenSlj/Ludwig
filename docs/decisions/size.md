# Decisions: how big the pages' modules may grow

The guards themselves stand in `tools/pad-check/common.mjs`.

## Ludwig Pad's module budget (V28, 2026-12-16)

- **Decision:** size is not a goal, speed is. Two gates bind: input p99 under 1 ms, and a load within 1.5 s. The size
  guards only catch unusual growth, such as a stray dependency or a piece of the library that slipped in.
- **To raise a guard:** first see where the bytes went (`node tools/wasm-size.mjs MODULE`). When it is the feature itself
  and both gates pass, raise it. The commit gives the bytes before and after, and what grew; no line here.
  A raise gives room for about three rounds: in the last week of 2026 the limit of the drawing was raised 24 times, which told nobody anything.
- **Measured** at gzip level 9 with the system zlib (`tools/gzip.mjs`): Node's own gave 1.6 KB more on CI than on a Mac for
  the same build. CI's build is still a little larger than a Mac's, by 0.05 % on 2027-01-01, so a check outside CI keeps a thousandth of each limit free.
- **`drafting.wasm` comes first,** right after the first paint. The files module comes when a file is first written or one of another program is read, the 3D module when 3D
  is first opened, or with the first solid, as Top shows it. The pad's own module is gone since 2026-12-27 (ON10); its pen is timed on `drafting.wasm`.
- **What the library costs, and what does without it** (found on the way, 2026-12-22 to 2026-12-26):
  - `{:.0}` and other decimals: 9 KB. Whole numbers, or the book's own number writer.
  - The library's reader of numbers: 14.8 KB. `json::from_str` is there already.
  - `to_lowercase`: 8 KB, the case table of all scripts.
  - `trim_end_matches` by a text: 5 KB, a general search. `strip_suffix`.
  - A text cut by bytes: a table of characters. `get`.
  - The library's sine and cosine: 8 KB. `ludwig_math`.
  - Maps by number: 10 KB; a set of borrowed names: 6 KB of sorting. Plain lists.
  - `join`: 1 KB for each kind of word. `card::joined`, 280 B.
- **Rejected:** one size pass after another; the one after families (2026-12-22) won about 2% a module.
