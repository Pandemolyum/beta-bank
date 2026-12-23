# Grade tables from OpenBeta's sandbag

`routes.csv`, `boulder.csv` and `LICENSE` are unchanged copies from [OpenBeta/sandbag](https://github.com/OpenBeta/sandbag) at commit [`88b2359`](https://github.com/OpenBeta/sandbag/tree/88b235957c12c0c4fe95adfc2a24468d09c105ad) (`src/data/` and the repo root). They are under the [MIT license](LICENSE), which requires its notice in every copy.

**Don't edit these files.** A changed row would make our conversions differ from OpenBeta's. To update them, copy the files from a newer commit and change the commit above.

[`grade.rs`](../../src/grade.rs) reads them. Each row is one step of difficulty, and grades in the same row are equally hard. One cell needs a correction, which is made in the code: the `yds` cell `5` in the row with score 11 is read as `5.0`.
