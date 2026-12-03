"""Write crates/gecko-lua/tests/fixtures/branch.msh: a pipe with a branch.

A cylinder of radius 1 along x from 0 to 5, and a branch of radius 0.5
along y from its axis at x = 2.5 to y = 2, fused: surfaces 1 (the pipe's
wall), 2 and 3 (its ends), 4 (the branch's wall) and 5 (its end). Coarse
on purpose — a mesh size of 1 — so that the fixture stays small; it is
the shape that matters, and a fun sheet along the branch's wall that goes
on through the pipe.

    python3 scripts/make_branch_fixture.py

Needs the gmsh Python module.
"""

from pathlib import Path

import gmsh

OUT = Path(__file__).resolve().parent.parent / "crates/gecko-lua/tests/fixtures/branch.msh"

gmsh.initialize()
gmsh.option.setNumber("General.Terminal", 0)
gmsh.model.add("branch")
occ = gmsh.model.occ
pipe = occ.addCylinder(0, 0, 0, 5, 0, 0, 1)
branch = occ.addCylinder(2.5, 0, 0, 0, 2, 0, 0.5)
occ.fuse([(3, pipe)], [(3, branch)])
occ.synchronize()
gmsh.model.mesh.setSize(gmsh.model.getEntities(0), 1.0)
for name, value in [
    ("Mesh.CharacteristicLengthMax", 1.0),
    ("Mesh.CharacteristicLengthFromCurvature", 0),
    ("Mesh.MinimumCirclePoints", 10),
    ("Mesh.MinimumCurvePoints", 3),
    ("Mesh.MshFileVersion", 2.2),
]:
    gmsh.option.setNumber(name, value)
gmsh.model.mesh.generate(2)
gmsh.write(str(OUT))
gmsh.finalize()
