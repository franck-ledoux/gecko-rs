// Gmsh project created on Sun Dec  6 17:06:09 2026
SetFactory("OpenCASCADE");//+
Sphere(1) = {0, 0, 0, 1, -Pi/2, PI, 2*PI};
//+
Sphere(1) = {0, 0, 0, 1, -Pi/2, Pi/2, 2*Pi};
//+
Box(2) = {0, 0, 0, 1, 1, 1};
//+
//+
BooleanIntersection{ Volume{1}; Delete; }{ Volume{2}; Delete; }
