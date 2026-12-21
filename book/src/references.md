# References

The papers, standards and documents behind the models in this book, grouped by topic. Each entry
says what etendue takes from it or why it matters here; the page that uses the idea links back to
it. Entries from vendors are marked as vendor notes: they are practice, not peer-reviewed work.
Where a work has a DOI, the link resolves through <https://doi.org>.

## Camera models and calibration

<a id="zhang2000"></a>
- Z. Zhang, "A flexible new technique for camera calibration", *IEEE Transactions on Pattern
  Analysis and Machine Intelligence* 22(11), 1330–1334, 2000.
  [doi:10.1109/34.888718](https://doi.org/10.1109/34.888718).
  Calibration from several views of a planar target, the setting of a `planar_intrinsics` stage
  and of the calibrations of this book.

<a id="brown1966"></a>
- D. C. Brown, "Decentering distortion of lenses", *Photogrammetric Engineering* 32(3), 444–462,
  1966. No DOI; the citation is as given in the photogrammetry literature.
  The origin of the tangential (decentering) terms $p_1$, $p_2$ of the Brown–Conrady model.

<a id="conrady1919"></a>
- A. E. Conrady, "Decentred lens-systems", *Monthly Notices of the Royal Astronomical Society*
  79(5), 384–390, 1919. [doi:10.1093/mnras/79.5.384](https://doi.org/10.1093/mnras/79.5.384).
  The earlier analysis of decentred lens systems that gives the Brown–Conrady model its second
  name.

<a id="steger2017"></a>
- C. Steger, "A comprehensive and versatile camera model for cameras with tilt lenses",
  *International Journal of Computer Vision* 123(2), 121–159, 2017.
  [doi:10.1007/s11263-016-0964-8](https://doi.org/10.1007/s11263-016-0964-8).
  A camera model for tilted lenses and sensors, the same family of problem as the tilted-sensor
  model used here; etendue's own tilt convention is calibration-rs's (OpenCV's), not Steger's.

<a id="opencv"></a>
- OpenCV documentation, "Camera Calibration and 3D Reconstruction" (`calib3d`), including the
  tilted-sensor (Scheimpflug) parameters $\tau_x$, $\tau_y$.
  <https://docs.opencv.org/4.x/d9/d0c/group__calib3d.html>.
  The convention for the camera frame, the distortion coefficients and the sensor tilt that
  calibration-rs, and so etendue, follows.

## Hand-eye calibration

<a id="tsai1989"></a>
- R. Y. Tsai and R. K. Lenz, "A new technique for fully autonomous and efficient 3D robotics
  hand/eye calibration", *IEEE Transactions on Robotics and Automation* 5(3), 345–358, 1989.
  [doi:10.1109/70.34770](https://doi.org/10.1109/70.34770).
  A classic solution of the hand-eye problem, the unknown camera-to-gripper transform that a
  calibration against robot poses recovers.

<a id="park1994"></a>
- F. C. Park and B. J. Martin, "Robot sensor calibration: solving AX=XB on the Euclidean group",
  *IEEE Transactions on Robotics and Automation* 10(5), 717–721, 1994.
  [doi:10.1109/70.326576](https://doi.org/10.1109/70.326576).
  Poses the hand-eye problem as $AX = XB$ on the Euclidean group, the form in which the
  [frames](models/frames.md) of a hand-eye cell are usually written.

<a id="daniilidis1999"></a>
- K. Daniilidis, "Hand-eye calibration using dual quaternions", *The International Journal of
  Robotics Research* 18(3), 286–298, 1999.
  [doi:10.1177/02783649922066213](https://doi.org/10.1177/02783649922066213).
  Another standard formulation of hand-eye calibration, solving rotation and translation together.

## Targets and detection

<a id="mallon2007"></a>
- J. Mallon and P. F. Whelan, "Which pattern? Biasing aspects of planar calibration patterns and
  detection methods", *Pattern Recognition Letters* 28(8), 921–930, 2007.
  [doi:10.1016/j.patrec.2006.12.008](https://doi.org/10.1016/j.patrec.2006.12.008).
  Compares chessboard and circular patterns for the bias that projection and lens distortion put
  on their detected centres, the reason a ring grid's centres are checked against ground truth here.

<a id="heikkila2000"></a>
- J. Heikkilä, "Geometric camera calibration using circular control points", *IEEE Transactions
  on Pattern Analysis and Machine Intelligence* 22(10), 1066–1077, 2000.
  [doi:10.1109/34.879788](https://doi.org/10.1109/34.879788).
  Calibration with circular control points, including a correction for the bias of their
  projected centres; the background to a ring grid's distortion-aware second pass.

<a id="ahn1999"></a>
- S. J. Ahn, H.-J. Warnecke and R. Kotowski, "Systematic geometric image measurement errors of
  circular object targets: mathematical formulation and correction", *The Photogrammetric Record*
  16(93), 485–502, 1999. [doi:10.1111/0031-868X.00138](https://doi.org/10.1111/0031-868X.00138).
  The photogrammetric analysis of the error that perspective and distortion cause in measuring a
  circular target's centre.

<a id="schmalz2011"></a>
- C. Schmalz, F. Forster and E. Angelopoulou, "Camera calibration: active versus passive
  targets", *Optical Engineering* 50(11), 113601, 2011.
  [doi:10.1117/1.3643726](https://doi.org/10.1117/1.3643726).
  Proposes high-resolution displays as active calibration targets and compares them with passive
  printed ones.

<a id="ha2015"></a>
- H. Ha, Y. Bok, K. Joo, J. Jung and I. S. Kweon, "Accurate camera calibration robust to defocus
  using a smartphone", *IEEE International Conference on Computer Vision (ICCV)*, 828–836, 2015.
  [doi:10.1109/ICCV.2015.101](https://doi.org/10.1109/ICCV.2015.101).
  A display target for calibrating a defocused camera.

<a id="reh2014"></a>
- T. Reh, W. Li, J. Burke and R. Bergmann, "Improving the generic camera calibration technique by
  an extended model of calibration display", *Journal of the European Optical Society – Rapid
  Publications* 9, 14044, 2014. [doi:10.2971/jeos.2014.14044](https://doi.org/10.2971/jeos.2014.14044).
  Models the refraction in a display's glass cover and the flatness of its top surface, the same
  effect a cover over an E-Ink target has.

## Calibrating a defocused camera

<a id="bell2016"></a>
- T. Bell, J. Xu and S. Zhang, "Method for out-of-focus camera calibration", *Applied Optics*
  55(9), 2346, 2016. [doi:10.1364/AO.55.002346](https://doi.org/10.1364/AO.55.002346).
  A calibration method for a camera that is out of focus; the blur budget asks the same question,
  what blur a calibration can tolerate.

<a id="cai2017"></a>
- B. Cai, Y. Wang, K. Wang, M. Ma and X. Chen, "Camera calibration robust to defocus using
  phase-shifting patterns", *Sensors* 17(10), 2361, 2017.
  [doi:10.3390/s17102361](https://doi.org/10.3390/s17102361).
  Phase-shifting circular-grating targets whose feature points stay locatable in a severely
  blurred image.

<a id="schmalenberg2024"></a>
- R. Schmalenberg and J. Zelek, "Out-of-focus camera calibration", *Journal of Computational
  Vision and Imaging Systems* 9(1), 50–53, 2024.
  [doi:10.15353/jcvis.v9i1.10013](https://doi.org/10.15353/jcvis.v9i1.10013).
  Compares phase-shifted circular gradient patterns with circle grids under blur, on a colour
  E-Ink display moved by a robot arm.

## Lens, focus and the sensor

<a id="emva1288"></a>
- European Machine Vision Association, *EMVA Standard 1288: Standard for Characterization of
  Image Sensors and Cameras*, Release 4.0, 2021. <https://www.emva.org/standards-technology/emva-1288/>.
  The sensor model behind the signal and noise chain: photons to electrons, shot and read noise,
  full well.

## Light and surfaces

<a id="saunderson1942"></a>
- J. L. Saunderson, "Calculation of the color of pigmented plastics", *Journal of the Optical
  Society of America* 32(12), 727, 1942.
  [doi:10.1364/JOSA.32.000727](https://doi.org/10.1364/JOSA.32.000727).
  The classical correction for the reflectance of a pigmented layer under a refracting surface,
  the effect that makes a print darker under a cover.

<a id="walter2007"></a>
- B. Walter, S. R. Marschner, H. Li and K. E. Torrance, "Microfacet models for refraction through
  rough surfaces", *Rendering Techniques 2007 (Eurographics Symposium on Rendering)*, 195–206, 2007.
  [doi:10.2312/EGWR/EGSR07/195-206](https://doi.org/10.2312/EGWR/EGSR07/195-206).
  The microfacet model in which the GGX distribution, the lobe of an anti-glare finish in the render, is described.

<a id="goral1984"></a>
- C. M. Goral, K. E. Torrance, D. P. Greenberg and B. Battaile, "Modeling the interaction of
  light between diffuse surfaces", *ACM SIGGRAPH Computer Graphics* 18(3), 213–222, 1984.
  [doi:10.1145/964965.808601](https://doi.org/10.1145/964965.808601).
  The radiosity method for the light exchanged between diffuse surfaces, the model of a matte
  enclosure's light.

<a id="ni-lighting"></a>
- D. Martin, "A practical guide to machine vision lighting" (vendor note, Advanced Illumination
  for National Instruments).
  <https://www.ni.com/en/shop/choosing-the-right-hardware-for-your-vision-applications/a-practical-guide-to-machine-vision-lighting.html>.
  Practitioner background on diffuse and dome lighting of shiny parts and on coaxial lights.

<a id="edmund-dome"></a>
- Edmund Optics, "Brightfield illumination with dome lights for machine vision" (vendor note).
  <https://www.edmundoptics.com/knowledge-center/application-notes/illumination/brightfield-illumination-with-dome-lights-for-machine-vision/>.
  Practitioner background on dome lights for shiny, curved parts and the size of the dome against
  the part.

## Robot kinematics and motion

<a id="nakamura1986"></a>
- Y. Nakamura and H. Hanafusa, "Inverse kinematic solutions with singularity robustness for robot
  manipulator control", *Journal of Dynamic Systems, Measurement, and Control* 108(3), 163–171,
  1986. [doi:10.1115/1.3143764](https://doi.org/10.1115/1.3143764).
  Damped least-squares inverse kinematics near singularities.

<a id="wampler1986"></a>
- C. W. Wampler, "Manipulator inverse kinematic solutions based on vector formulations and
  damped least-squares methods", *IEEE Transactions on Systems, Man, and Cybernetics* 16(1),
  93–101, 1986. [doi:10.1109/TSMC.1986.289285](https://doi.org/10.1109/TSMC.1986.289285).
  The damped least-squares method applied to manipulator inverse kinematics.

<a id="buss2004"></a>
- S. R. Buss, "Introduction to inverse kinematics with Jacobian transpose, pseudoinverse and
  damped least squares methods", 2004 (lecture note).
  <https://www.math.ucsd.edu/~sbuss/ResearchWeb/ikmethods/iksurvey.pdf>.
  A readable derivation of the damped least-squares step used by the IK solver.

<a id="brandstotter2014"></a>
- M. Brandstötter, A. Angerer and M. Hofbaur, "An analytical solution of the inverse kinematics
  problem of industrial serial manipulators with an ortho-parallel basis and a spherical wrist",
  *Proceedings of the Austrian Robotics Workshop*, Linz, 22–23 May 2014. No DOI.
  The closed-form IK of OPW arms.

<a id="ruckig"></a>
- L. Berscheid and T. Kröger, "Jerk-limited real-time trajectory generation with arbitrary target
  states", *Robotics: Science and Systems XVII*, 2021.
  [doi:10.15607/RSS.2021.XVII.015](https://doi.org/10.15607/RSS.2021.XVII.015).
  The Ruckig algorithm that generates the jerk-limited point-to-point profiles of a motion.

<a id="nelder1965"></a>
- J. A. Nelder and R. Mead, "A simplex method for function minimization", *The Computer Journal*
  7(4), 308–313, 1965. [doi:10.1093/comjnl/7.4.308](https://doi.org/10.1093/comjnl/7.4.308).
  The derivative-free simplex search the head optimiser uses.

## Rendering

<a id="cycles"></a>
- Blender Foundation, "Cycles" (render engine manual).
  <https://docs.blender.org/manual/en/latest/render/cycles/index.html>.
  The path tracer that renders the synthetic images.
