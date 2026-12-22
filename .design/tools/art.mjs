// Pixel art sources. One character is one pixel.
// Cat keys: K line, F fur, S stripe, W muzzle, I ear, E eye, P eye shine, N nose, . empty
const TOP = [
  "................",
  ".KK..........KK.",
  ".KFK........KFK.",
  ".KIFK......KFIK.",
  ".KIIFKKKKKKFIIK.",
  ".KFFFFFFFFFFFFK.",
  "KFFFFFFSSFFFFFFK",
  "KFFFFFFSSFFFFFFK",
];
const BOTTOM = [
  "KFWFFFWNNWFFFWFK",
  "KFFFFWKWWKWFFFFK",
  ".KFFFFWKKWFFFFK.",
  "..KKFFFFFFFFKK..",
  "....KKKKKKKK....",
];
const EYES = {
  idle:    ["KFFEPFFFFFFEPFFK", "KFFEEFFFFFFEEFFK", "KFFEEFFNNFFEEFFK"],
  sending: ["KFFKEFFFFFFKEFFK", "KFFKEFFFFFFKEFFK", "KFFFFFFNNFFFFFFK"],
  success: ["KFFKKFFFFFFKKFFK", "KFKFFKFFFFKFFKFK", "KFFFFFFNNFFFFFFK"],
  client:  ["KFFFFFFFFFFKKFFK", "KFFKKFFFFFFEPFFK", "KFFFFFFNNFFEEFFK"],
  server:  ["KFKFKFFFFFFKFKFK", "KFFKFFFFFFFFKFFK", "KFKFKFFNNFFKFKFK"],
  offline: ["KFFFFFFFFFFFFFFK", "KFKKKFFFFFFKKKFK", "KFFFFFFNNFFFFFFK"],
};
// Marks sit to the right of the face: A accent, G ok, Y client, R server, M muted
const MARKS = {
  idle: [],
  sending: ["...", ".A.", "A.A", ".A."],
  success: [".G.", "GGG", ".G."],
  client: ["YYY", "..Y", ".Y.", "...", ".Y."],
  server: ["RR.", "RR.", "RR.", "...", "RR."],
  offline: ["MMM", "..M", ".M.", "M..", "MMM"],
};
export const face = (state = "idle") => [...TOP, ...EYES[state], ...BOTTOM];
export const mascot = (state) =>
  face(state).map((row, y) => "..." + row + ((MARKS[state][y] ?? "") + "...").slice(0, 3));
export const states = Object.keys(EYES);

export const catColors = { K: "catLine", F: "catFur", S: "catStripe", W: "catMuzzle", I: "catEar", E: "catEye", P: "catShine", N: "catNose",
  A: "accent", G: "ok", Y: "client", R: "server", M: "muted" };

// Icons are drawn on an 8x8 grid and shown at 16x16, so every stroke is 2px.
export const icons = {
  folder:   "........ ###..... ######## #......# #......# #......# ######## ........",
  file:     ".####... .#..##.. .#...#.. .#...#.. .#...#.. .#...#.. .#####.. ........",
  search:   ".###.... #...#... #...#... #...#... .###.... ....#... .....#.. ........",
  plus:     "........ ...#.... ...#.... .#####.. ...#.... ...#.... ........ ........",
  close:    "........ .#...#.. ..#.#... ...#.... ..#.#... .#...#.. ........ ........",
  right:    "..#..... ..##.... ..###... ..####.. ..###... ..##.... ..#..... ........",
  down:     "........ ........ #######. .#####.. ..###... ...#.... ........ ........",
  send:     "#....... ###..... #.###... #...###. #.###... ###..... #....... ........",
  save:     "#######. #.##.##. #.##.##. #.....#. #.###.#. #.###.#. #######. ........",
  gear:     "..#..#.. .######. ###..### .#....#. .#....#. ###..### .######. ..#..#..",
  sun:      "...#.... .#...#.. ..###... #.###.#. ..###... .#...#.. ...#.... ........",
  moon:     "..###... .##..... ##...... ##...... ##....#. .#####.. ..###... ........",
  history:  ".#####.. #..#..#. #..#..#. #..###. #.....#. #.....#. .#####.. ........",
  globe:    "..###... .#.#.#.. #..#..#. #######. #..#..#. .#.#.#.. ..###... ........",
  lock:     "..###... .#...#.. .#...#.. #######. ###.###. ###.###. #######. ........",
  link:     "####.... #..#.... #..####. ####..#. ...#..#. ...####. ........ ........",
  copy:     "#####... #...#... #.#####. #.#...#. ###...#. ..#...#. ..#####. ........",
  trash:    "..###... #######. ........ .#####.. .#.#.#.. .#.#.#.. .#####.. ........",
  warn:     "...#.... ..###... ..#.#... .##.##.. .#####.. ###.###. #######. ........",
  check:    "........ ......#. .....##. #...##.. ##.##... .###.... ..#..... ........",
  error:    ".#####.. ##...##. #.#.#.#. #..#..#. #.#.#.#. ##...##. .#####.. ........",
  code:     "........ ..#..#.. .#....#. #......# .#....#. ..#..#.. ........ ........",
  braces:   ".##..##. .#....#. .#....#. #......# .#....#. .#....#. .##..##. ........",
  layout:   "######## #..#...# #..#...# #..##### #..#...# #..#...# ######## ........",
  reset:    "..#..... .####... ..#..#.. ......#. #.....#. .#...#.. ..###... ........",
  zoom:     "###..### #......# #......# ........ #......# #......# ###..### ........",
  more:     "........ ........ ........ ##.##.## ##.##.## ........ ........ ........",
  tag:      "####.... #...#... #.#..#.. #.....#. .#...#.. ..#.#... ...#.... ........",
  pencil:   ".....##. ....#.## ...#..#. ..#..#.. .#..#... ##.#.... ###..... ........",
  device:   "######## #......# #......# #......# ######## ...##... .######. ........",
  inbox:    "...#.... ...#.... .#####.. ..###... ...#.... #.....#. #######. ........",
  paw:      "..#..#.. ..#..#.. #......# #.####.# ..####.. .######. .##..##. ........",
};
