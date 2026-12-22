# The studio

etendue studio is the desktop app. It designs heads and rigs from your component library, builds
and plays a cell in 3-D, programs and jogs the robot, shows what every camera sees, and
generates and calibrates datasets.

To install it, see [Installation](installation.md#the-desktop-app). A build from source also runs
in a browser, with [some limits](#in-a-browser).

![The studio in the Cell workspace with the hand-eye calibration example (closed_loop_ur5e) at a capture](images/workcell-hero.webp)

## The window

- **The header** shows the open cell (a ● after its name marks unsaved changes), **Undo** and
  **Redo** (⌘Z and ⇧⌘Z; Ctrl+Z and Ctrl+⇧Z on Windows and Linux), a quick desktop **Import…**
  button beside the **File** menu, and the light/dark theme.
- **The rail** on the left switches the workspace:
  - **Projects** starts with what the open project is for, what came out and what is open, then
    shows a card per cell (a cell opens in **Cell**): its title, what it holds and, in the desktop
    app, an image and the results of its dataset. **Edit summary** changes the texts, the cells'
    titles and the cell to look at first, in a project opened for writing. The desktop
    app also lists the projects it finds: the folders of `local/projects/` in its data root that
    hold an `etendue-project.json`, the examples, and the projects imported before
    (**Import folder…**). See [Projects and the library](library.md).
  - **Library** organises the reusable components (**Components**), the optical triangulation
    **Head Designer**, the volumetric **Rig Designer**, and **Stations & Robots** presets. See
    [Projects and the library](library.md#in-the-studio).
  - **Cell** is where an idea is tried: the 3-D cell, lit by its own lights, with every camera's
    image under it; the scene tree at the left; at the right the selected element's settings, or how
    the cameras' image is made and rendered. The **Motion** dock programs and jogs the robot.
  - **Evaluate** generates the cell's dataset, detects and calibrates it against the truth, and
    looks at real datasets.
- **The playback bar** along the bottom plays, pauses, scrubs and loops the scenario at a chosen
  speed. Captures are marked on the timeline.
- **The status bar** under it names the open project, the first target and the cell's cameras,
  lasers and lights.

Every edit is applied at once, and the views follow. An edit that would make the scene invalid
(an item attached to nothing, a start pose outside the joint limits) is refused with the reason,
and nothing changes. Whatever the kernel refuses shows the same way: in a pane, a red box with the
kernel's message and the document paths it names; after an action (an export, Resolve IK), a red
notice with the same message.

**Units.** Figures read the same in every workspace: lengths in mm (µm below a millimetre),
angles in degrees, pixels in px, motion times in s, exposures in µs, laser power in mW,
wavelengths in nm and shares in %. Documents store SI units (m, rad, s); see [Formats](formats.md).

## The File menu

Everything that opens, saves or exports is in the **File** menu.

| Item | What it does |
|---|---|
| **Open project…** | Open a project folder (one with `etendue-project.json`): its cells and its library. See [Projects and the library](library.md). |
| **New project…** | Make a project in an empty folder, with a copy of the examples' library and its defaults, and no cells yet. |
| **Reopen _name_** | (Browser) Open the project of an earlier session again, once the browser allows it. |
| **Open scene…** | Pick a scene file, and optionally its scenario in the same dialog. Robots are found by the scene's paths, else in the app's robot library. |
| **Import…** | (Desktop app) Register a private `dataset.toml`, `calibration.json` export, or `scene.json` persistently in **Evaluate**. |
| **Open files…** | (Browser) Choose a scene, an optional scenario and the robot files it needs. Dropping files on the window does the same. |
| **Import tool poses…** | Replace the scenario with a stop-and-shoot one built from a file of tool poses, as [`etendue scenario from-poses`](cli.md#scenario-from-poses) does. |
| **Save**, **Save as…** | Write the scene, and its scenario as `scenario.json` next to it. Robot paths are rewritten relative to where it is saved. A built-in example is never overwritten: saving it asks where. In a browser, **Download scene** downloads both files. |
| **Save as a cell of _project_…** | Add the scene and scenario to the open project as a new cell folder, listed in its manifest. |
| **Check _project_…** | (Desktop app) Check the open project as [`etendue project check`](cli.md#project-check) does, on the same code: every cell loads and its scenario compiles, every library item, the defaults and the robots. The dialog lists each problem, and notes the copies whose source in your bank has changed. |
| **Export** | The capture poses of a robot (CSV or JSON), its joint trajectory (CSV), the motion report (JSON), the scenario, or the baked motion. The formats are those of [`etendue export`](cli.md#export). |
| **Export ▸ Motion to a folder (as etendue export)…** | (Desktop app) Pick a folder and write what `etendue export --captures captures.csv --trajectory trajectory.csv --report motion_report.json --resolved scenario_resolved.json` writes, from the cell as edited, byte for byte the CLI's files. |
| The cells | The open project's cells (at start, the built-in examples). Choose one to open it. |

A scene that does not validate leaves the previous one open and lists its problems.

## Library, Head Designer & Rig Designer

Inside **Library**, four tabs keep hardware design modular before anything is placed in a cell:
- **Components**: browse built-ins, your shared bank, and the open project (`Sensors`, `Lenses`,
  `Lasers`, `Targets`, `Cameras`, `Heads`, `Rigs`, `Mounts`, `Procedures`) with visual previews and
  form editors, and place compatible items directly with **Add to scene**.
- **Stations & Robots**: compare illumination stations (including `calib-light` 405 nm
  `indirect_annular` bowl geometry and sector presets) and imported robot kinematics/meshes.

### Head Designer

In **Library ▸ Head Designer**, design a laser-triangulation head — a camera and a line laser fixed
to its body — against the window it must measure in. The designer works on the project's library,
not on the open cell, and persists across workspace switches. A head the kernel refuses says why,
with **Start again from the project's head**. The physics is in
[Triangulation heads](models/heads.md), and the
[head design tutorial](tutorials/head_design.md) walks through it.

**Design** (left): **Parts** and **Camera** stay open by default for fast iteration, while secondary
parameter groups (**Lens**, **Laser**, **Exposure**, **Window**, **Optimise**, and lens search)
collapse cleanly with live one-line summaries; **Save to library** and **Place in cell** stay pinned
in a sticky bottom action bar:
- **Parts**: a sensor, a lens and a laser from the library, or a saved head.
- **Camera**: f-number, focus distance and sensor tilt.
- **Laser**: its baseline off the camera axis, its height, the point on the axis it aims at, and
  where it is focused. A laser the library does not give a fixed focus is focusable;
  **Focus at the aim** focuses it at the aim point again.
- **Exposure**: the exposure time, the laser's power, the surface's reflectance and the SNR the
  stripe's dimmest point must reach. **Exposure for SNR** and **Power for SNR** set the exposure
  (at this power) or the power (at this exposure) that reaches it ([Stripe radiometry and
  SNR](models/radiometry.md)).
- **Window**: its depth along the laser, its width along the line, and the largest blur allowed.
- **Scheimpflug** tilts the sensor and refocuses so the plane of best focus is the laser plane.
- **Optimise** searches the tilt (or keeps the sensor square), the focus and the f-number for the
  smallest worst blur over the window, starting from the current design. **Apply** takes the
  result; **Discard** drops it.
- **Search _n_ lenses** optimises the head with every lens in the library and ranks them: the
  most of the window seen first, then the smallest worst blur. Each row also shows the coarsest
  depth per pixel, since a shorter lens blurs less but resolves depth more coarsely. **Apply**
  takes that lens and its setting.
- **Save to library** writes the head to `library/heads/<id>.json`. **Place in cell** adds its
  camera and laser to the open cell, under the selected frame.

**Section** (centre, top): the plane through the camera axis across the laser plane, to scale:
the sensor, the principal planes H and H′, the pupils, the field, rays from the window's near,
middle and far points, the laser and its window, the plane of best focus with its depth of field,
the Scheimpflug hinge, and the laser's waist. Drag the handles to move the focus, the aim, the
laser and the window. **Lens** zooms onto the camera; the mouse wheel zooms and a drag pans.
**3-D** shows the same head in three dimensions, the window coloured by blur.

**Map** (centre, bottom left): the window on the laser plane, face on, coloured by total blur
(defocus and diffraction), depth per pixel (**dZ/px**), millimetres per pixel along the line
(**Lateral/px**), the triangulation **Angle**, the **Stripe** width, the stripe's **SNR** or its
**Signal** in electrons. Hatched samples are out of view; a white contour marks the blur limit. On
SNR and Signal, a black contour marks the target SNR and saturated samples are magenta.

**Along the laser** (centre, bottom right), from the window's near end to its far end:
- **Sensor**: the camera's image with the laser line at seven ranges. Triangulation is the line
  moving across the image as the range changes. Each line is labelled with its range and its
  width: the laser beam's thickness imaged across the stripe, combined with the camera's blur.
- **Blur**: the blur and the stripe's width in pixels against range, with the blur limit.
- **Resolution**: depth and lateral resolution (µm per pixel) against range.

**Figures** (right): the window's coverage and worst values, the stripe's width, the stripe's
radiometry (its dimmest and brightest points, the share that saturates, and the exposure and power
the target SNR needs and that saturate), the Scheimpflug setting, and the camera's derived optics: `fx` and how it changes with focus, magnification,
working f-number, Airy disc and pupils.

### Rig Designer

In **Library ▸ Rig Designer**, repeat one unit — a camera from the library, or a head with its
laser — as a stereo pair or a ring, and see what the rig covers. Like **Head Designer**, it works on
the library and saves across workspace switches. The model is in
[Working volume and rig coverage](models/coverage.md), and the
[rig tutorial](tutorials/rig_layout.md) walks through it.

**Design** (left) — **Unit** and **Arrangement** stay open while **Coverage** collapses by default
with its box summary:
- the unit;
- **Stereo** (baseline, working distance, converging or parallel) or **Ring** (k cameras,
  radius ρ, tilt φ or converging at the working distance, phase, image orientation);
- the box the rig is judged over (width, near and far along the rig axis), the blur a camera may
  have at a point it sees, and the voxel grid (32³ to 64³);
- **Focus on the working distance**: a camera with optics is refocused on the working distance
  unless you turn this off;
- **Save to library** writes `library/rigs/<id>.json`; **Place in cell** adds a rig frame with its
  cameras and lasers to the open cell.

**3-D view** (centre, top): the rig over its box, every camera's field and laser fan, and the
voxels seen by at least one camera, by two or more, or measured by a laser and its own camera.

**Slices** (centre, bottom): the coverage through the rig axis (**Side**) and across it at the
working distance (**Top**), to scale. On the side view, a band on each camera's axis marks its
depth of field for the blur limit. Handles drag the working distance, ρ, φ and the box. Beside
them, a chart shows the volume seen by two cameras, and the volume measured, against the tilt φ.

**Figures** (right): the baseline or neighbour distance, the tilt, the angle between the axes,
where they meet, and the volumes.

## Cell

The cell itself in 3-D, lit by its own lights: the robots in a satin paint of their meshes'
colours, the parts, the rig hardware (camera bodies, laser modules, mounting plates), the targets
in their housings (an e-paper reader drawn as the device, held on the flange), the lights (a
station glows at its radiance) and an enclosure in its frame of aluminium profiles, with soft
shadows from one key light (a display aid, below).

**Scene tree** (left): the frame hierarchy — the world, robots and their links, rigs, cameras,
lasers, lights, targets and parts.
- **+** opens a single compact add menu (frame, rig, camera, laser, light, target, or
  `IndirectAnnular` station preset, plus robots from the library).
- **+ › Robot library…** compares the robots the studio carries: their axes, joint ranges and
  speeds, and how far each one's tool reaches. From there you add a robot, or replace the selected
  one in place (refused if the program no longer fits its joints).
- The bin removes the selected item and everything attached to it.

**Viewport** (centre): the cell in 3-D, with textured robot links, lab table, camera frusta, laser
fans, lights, enclosure walls and targets. A part is drawn from its mesh: in the materials its glTF
file states (a base colour or a metalness on any material), its colours and metal, in the 3-D view;
in a plain matte grey of its `reflectance` (the renderer's grey without one) in the camera previews,
which see the physical surface, and in the 3-D view too when its file states no materials. A part
whose mesh does not load (not found, or a scene that is not a file) is drawn as its frame's axes.
A robot is drawn in a satin, clear-coated paint of its meshes' own colours, an e-paper target as
its reader (rounded body, recessed display, buttons, and the holder on the robot's flange) and an
enclosure in a frame of aluminium profiles. Drag to orbit; with the viewport focused, the arrow keys orbit (Shift for
larger steps), `+` and `−` zoom and `0` resets the view. Click an item to select it. **Camera Views** and **Motion**, at the
right of the playback bar, show the cameras' images or the robot's program.

**How the view is lit.** There is one view style, shared by the 3-D view and every camera preview:
the cell lit by its own lights at their stated power, with one exposure. The exposure is metered on
the target's white over the program's captures, or locked so a change of a light's power shows. The
view's bar holds icon toggles, each with a tooltip: the camera frustums, the frames' axes, the laser
hexagon (beside the cameras), the auto exposure (locked, a slider appears beside it; its tooltip gives
the exposure and what the meter counts) and an info mark that says what the view assumes. The 3-D
view maps light to the screen with a filmic curve (AgX, Blender's default), so bright walls roll off
instead of clipping; the camera previews keep a sensor's linear response. The 3-D view's exposure is
capped so the brightest large matte surface (an enclosure's walls at their solved radiance, or white
paint lit as the target is) lands near 0.8 of the display's white: an e-paper white reflects about
0.2, so keyed on it alone a white cell and a white robot wash out. The camera previews keep the
exposure keyed on the target's white. A cell without an enclosure gets a faint fill in the 3-D view
only, so what its lights leave dark stays legible; the previews never see it. The cell's lights cast
no shadows, and the Blender photometric render is the reference.

**Display aids of the 3-D view.** None of these reaches a camera preview, a meter or a number: one
key light from above (where the cell's overhead lights are, else from the front) that casts soft
shadows from the robot, the parts, the rig hardware and the target onto the floor and each other; a
faint studio environment that metal (the rig's plates, the reader's holder, the enclosure's frame)
reflects; the walls' light probe (below) at 40 % on what stands in the cell, so the key light can
give it form; ambient occlusion and a thin outline; the robot's normals smoothed across its casings'
soft edges; a studio backdrop and a floor that fades into a sweep in the theme's shades; the cameras
and lasers as industrial housings (a 29 mm camera body with its lens, a 16 mm laser module, the posts
and plate they stand on: typical sizes, since a scene states only optics). The info mark lists them.
On software WebGL the shadows, the environment, the occlusion and the surface finish are off.

- **The floor and the machine base.** The floor is the shop floor. A cell whose parts reach well
  below its mounting plane (the lowest robot base or enclosure floor), such as a frame on its feet,
  stands on the floor at its lowest part. A cell with nothing below the mounting plane stands on a
  machine base the view draws: an aluminium top plate sized to the cell's footprint (the robot
  bases, enclosures, fixed rigs and lights on the plane, with a 0.1 m margin, an opening where a rig
  reaches through), powder-coated legs, rails and levelling feet, its top at the mounting plane and
  the floor 0.8 m below. The base is not in the scene document and no camera preview sees it; laser
  sheets still stop on the mounting plane.
- **The robot's finish.** A robot whose file states one material is painted in its maker's scheme
  where the view knows it: a FAIRINO in glossy white, white joint end caps each framed by an orange
  ring, light-grey sleeves where the upper-arm tubes meet the joints, the tool flange in bare
  aluminium (from the maker's product photographs; the tones are matched by eye). Any other
  one-material robot takes a generic cobot scheme (graphite caps and sleeves, bare flange). The caps,
  rings, sleeves and flange are found on the link meshes from the URDF's joint axes. A robot whose
  file states several materials (UR5e, ABB) keeps its own colours. All take a fine orange-peel
  relief and a clear coat.
- **Materials by name.** A part's glTF material is drawn by its name from the studio's display
  library (see [Scenes](scenes.md#part-materials)); an unknown name keeps the file's own PBR
  material. A part's `reflectance` stays what the camera previews and the photometric render use.
- **Lights' faces.** An annulus is drawn with its soft edges (`edge_taper`) and an `area` light as
  a glowing rectangle at its size, both at their radiance through the view's exposure.

**View aids in the toolbar**, all off at first and none seen by a camera preview:

- **Annotations** label every part (its id, less the prefix all parts share), light (kind, size
  and power), rig (its cameras and lasers), target and robot, on leader lines, in two columns
  beside the cell.
- **Section** cuts the cell through the fixed rig's axis (else the robot's base), the half nearer
  the eye removed, the cut faces filled; the robot stays whole.
- **Service envelope** (with a fixed rig) draws the keep-out about each fixed rig's axis, a
  translucent cylinder of the radius in the field beside it (150 mm by default), with the access
  from above: what the sensor needs to be exchanged. A scene does not state it; it is a setting of
  the view.

**An enclosure's light.** A cell with an enclosure (a white cell) is solved in the studio: the
radiosity of its matte walls lit by its `area` strips (16 patches along each axis),
once each edit has settled and again only when the box or its strips change (about half a second;
moving a robot or a camera does not solve it again). Each wall is then drawn patch by patch at its
computed radiance, through the view's exposure, and the walls' light reaches everything else as a
light probe: the walls' radiance seen from where the targets are (their mean position over the
captures), projected on order-2 spherical harmonics, so every surface takes it by the direction it
faces (within about 1 % of the kernel's irradiance at that point; the same light at every point of
the cell). The camera previews see it too. The auto exposure meters it: the target's white counts
the light the walls return to it (the exposure's tooltip gives the irradiance).
What it leaves out: nothing in the cell shades the walls or takes their light (the robot, the rig
and the targets: it is the empty cell's light, an upper bound), the walls are matte, and only
`area` lights bounce (an annulus in an enclosure lights the target directly only).

**Inspector** (right): with **world** selected (scene overview), buttons lead to **Generate a
dataset & calibrate →**, **Show the cameras**, **Plan & jog trajectory**, or **Import
dataset…**. Selecting any entity keeps dynamic runtime settings at the top, strictly separated from
hardware definitions:
- **Dynamic state** (expanded): interactive 16-sector SVG LED ring and **Uniform / Shot A / Shot
  B** illumination switcher (**Illumination station**), target cover state (`As printed` /
  `Clear cover` / `Anti-glare`), robot initial/live joints, and attachment `Placement` (mm and °).
- **World** and **Hardware specs** (a light's are open, others folded with a summary; with an **Open
  component library…** link): camera image size/intrinsics/distortion/optics, laser
  wavelength/fan/waist, target print layout and surface reflectance, and annular geometry
  (`bowl_rise_m`, `side_wall_height_m`, `baffle_height_m`).
- **A light's shape**: turn it into a point, a spot, a rectangular panel or a flat ring or disc; the
  power stays. Each has its own sizes: a point's radius, a spot's cone and soft edge, a panel's
  width and length, a ring's radii and the widths over which its two edges fade.
- **An enclosure** (**Add to the scene → Enclosure (white box)**, a 2 m cube to start with): its
  interior size, the walls' reflectance, and each face as the walls, with a reflectance of its own, or
  open. It is placed, renamed, attached and removed as any other element.
- **A robot's or a part's surface**: its reflectance, or the default grey.
- **How a target reflects** (**See how it reflects**, under **Target cover state**; also in the
  Library's target editor): the target's surface under one light and one camera, in 3-D, with the
  contrast of the print and the mirrored light against the camera's angle. Click a curve to move the
  camera. Put a **polarising film** on the light, on the camera or on both, turn its axis, and set
  how much it passes (transmittance) and how well it blocks (extinction). The table compares no films,
  parallel ones and crossed ones. Crossed films remove most of the glare and cost most of the print's
  light; they remove it completely only when one film lies along or across the plane of the light and
  the camera, or the light comes straight on. The surface's settings there are the target's own. How
  much of the print's light loses its polarisation is an assumption to set until it is measured, and
  metals are not described. Renders and the predicted score do not take films yet.
- **A target's device and kind** (in its hardware specs): the **device** is what the target is
  housed in, a machined plate or an e-paper reader (four PocketBook models), drawn around it in
  the 3-D view; for a reader, the editor shows its display's size and whether the pattern fits
  it. Among the kinds, **Coded RingGrid** starts from a grid that fills the device's display (a
  plate takes the largest reader's), with its lattice, coding, rows, columns, pitch and radii to
  edit, and four pitches to start again from. The device changes nothing in the ground truth,
  the render or the calibration.
- **Lay out cameras**: select a rig and enable **Layout** to parametrise mono, stereo, or ring rigs
  (count, radius, working distance, tilt, phase, image orientation, and **One laser per camera**).

### Cell builder

**New cell…** (above the scene tree) builds a cell from [library](library.md) items, step by step,
in place of the open one. The steps replace the scene tree and the Inspector; the 3-D view
shows the cell as it is built. Each step marks what it still needs.

1. **Optics**: a camera or a head (a camera with its line laser) from the library. **Design
   optics…** opens **Library ▸ Head Designer**, where a new design saves to the library. With a rig
   design and no optics chosen, the design's own cameras are used.
2. **Rig**: **One camera** (the optics, on a rig frame), or a **Rig design** from the library,
   whose layout places the optics at each of its positions. Each position's camera can be renamed
   and can be given its own library camera (a stereo pair of two calibrated units, say). The rig
   keeps its [layout](scenes.md#rig-layouts) only while its cameras are the layout's own; renamed
   or individually chosen cameras make a plain rig.
3. **Mounting**:
   - **Eye-in-hand**: the rig rides on the robot's tool flange;
   - **Eye-to-hand**: the rig stands on a fixed **stand** frame (its pose on the world, and the
     rig's pose on it), and the robot holds the target on its flange.

   What sits on the flange goes through a **mount** from the library (its flange-to-device pose),
   or through a pose you type.
4. **Target**: a target from the library and, eye-in-hand, where it lies in the cell. The step
   compares the target with the camera's field of view at the **working distance** (the rig
   design's, else a head's window or a camera's focus distance, else 0.5 m; you can type
   another): it warns when the target spans less than a fifth or more than nine tenths of the
   image width there.
5. **Robot**: a robot from the robot library, its id, its base on the world, and the joints the
   cell starts at. **Aim at the target** asks the kernel's inverse kinematics for joints that face
   the rig and the target at the working distance (the rig over the target, or the target in front
   of the rig), and says when no joints reach that pose.
6. **Review**: the description, what the cell is made of, and anything still missing.

From the Target step on, the kernel checks the cell at its start pose: how many of the target's
points each camera sees, and how far the target is along each camera's axis. **Build cell** makes
the cell the open document as one undoable edit, with an empty program; **Cancel** puts back what
was open. The result is an ordinary `scene.json` (and `scenario.json`): save it with **Save as
cell** (into an open project) or **Save**. The bank and built-in items the cell used are copied
into the open project's library when it can be written.

### Motion dock

Open **Motion** from the bottom bar of **Cell** to switch between **Program**, **Jog** and
**Generate poses**.

### Program

The scenario's steps, one row each: what the step does, how long it takes and which limit sets
its speed (a joint, velocity/acceleration/jerk, and the percentage of that limit used). A pin
marks a pose move whose joint configuration is stored, a badge its speed scale, and a ⚠ a motion
warning; hover over it to read the warning:
- the inverse kinematics found the pose only from a restart, so the arm may switch to another
  configuration and swing far;
- a joint comes within 2° of its limit;
- the move passes near a singularity;
- the joints jump between the waypoints of a straight-line move.

The line above the steps gives the program's duration, captures and warnings. Click a capture to
move the playhead to it. Hover over a step to move it up or down, or delete it.

**Resolve IK** stores the joint configuration of every pose move, so the arm can never switch
configuration when the program is compiled again (see
[Scenes and scenarios](scenes.md#the-scenario)).

### Jog

Move a robot by hand, from where the program has it at the playhead (pause first).

- Joint sliders J1–J6; joints within 5° of a limit are flagged.
- The tool pose in the robot's base, and the manipulability, which falls to zero at a
  singularity.
- Cartesian steps along or about the **Tool** or **Base** axes, with a chosen step size.
- In the 3-D view, a gizmo on the tool drags it, solving the inverse kinematics from the current
  joints. A pose the arm cannot reach is reported, and the arm stays where it was.
- **Add PTP step** appends a move to the jogged pose, with its joints stored. **Add PTP +
  capture** adds a capture after it.
- **Re-teach here** replaces a chosen step's target with the jogged pose: a pose move stores the
  joints, a straight-line move takes the tool pose.

The [robot tutorial](tutorials/robot_program.md) walks through it.

### Generate poses

Calibration viewpoints on spheres around a target, as
[`etendue scenario sphere`](cli.md#scenario-sphere) makes them:

- the **robot**, the **sensor** (a rig or camera) and the **target**: the robot carries the
  sensor (eye-in-hand), or the target past a fixed sensor (eye-to-hand);
- the sphere **radii**, the polar angle **θ** and azimuth **φ** ranges with their step counts,
  and the **roll** angles;
- **seen**: the share of the target every camera must see;
- **speed** (the speed scale) and **Return home at the end**.

The 3-D view marks every candidate pose: green kept, amber not seen or infeasible, red
unreachable. The counts are shown, and **Apply _n_ poses** replaces the program with the tour.
How the generator works is in [Pose generation](models/poses.md).

**Suggest poses**, below, chooses fewer of the kept poses, the ones that calibrate the cell best,
as [`etendue scenario plan`](cli.md#scenario-plan) does:
- **poses**: how many to keep;
- **noise**: the pixel noise the prediction assumes (it scales every σ alike).

It shows the predicted **system σ**, how far the calibrated cell would misplace a point it knows
in the robot's base, for the suggested poses and for the kept ones thinned evenly to the same
number (the grid). The chart draws both against the number of poses, with the chosen number
marked, to pick a budget from. **Apply _n_ suggested poses** replaces the program with them, in
the tour's order. The prediction is of a rig hand-eye calibration with the rig refined and the
robot's poses exact.

### The 3-D view and the joint chart

The 3-D view draws each robot's tool path over the program, with a dot at every capture. Steps
alternate between two tones, a step with a warning is drawn in the warning colour, and the move
at the playhead in the accent colour. Point at the path to mark the nearest sample; click to
move the playhead there.

**Joints** (below the view) charts the joint **Position** (degrees), **Velocity** or
**Acceleration** over the scenario; the last two are in percent of each joint's limit, with the
limits drawn at ±100 %.

### The cameras' images

Every camera's image stands under the 3-D view, or beside it, so an edit and what the cameras see of
it are in sight together. The buttons at the right of the playback bar arrange them: hide the 3-D
view, turn the split, or hide the cameras (**Camera Views**); drag the divider to resize.
**Camera image**, above the Inspector, holds what makes the image: what the views show (**View**), the
render of the pose (**Render**), **Blur**, and the predicted score. **Element** goes back to the
selected element; selecting one does too.

A corner the robot's own arm hides from a camera is drawn as a dot in the defect colour instead of a
cross ([self-occlusion](models/closed_loop.md#self-occlusion)); the studio loads each robot link's mesh
for this, and without the built meshes nothing is hidden. The observation preview and **Suggest poses**
leave hidden corners out, as the command line does.

**Reflections**, in **View**, shows where each camera sees the cell's light mirrored
in the target's cover ([the mirror footprint](models/photometry.md#checking-a-cell-the-mirror-footprint)):
in the 3-D view each camera's footprint on the light, in the camera's colour, its part on the
emitting area filled (the camera under the pointer drawn stronger); on each tile the veiled part
of the image shaded, and the lowest contrast left in view in the tile's header; in the panel the
share of views over the program passing each tier, and the worst view, a click on which moves the
timeline there. It follows the playhead and edits of the light. It is a geometric criterion on a
clear cover: it ignores the cover's inter-reflections and the lens's flare. In a solved enclosure
its contrast counts the walls: the light they return to the print and the veil they mirror in the
cover (the note with them says what that leaves out); until the cell is solved it says the
walls are not judged.

Each camera's tile header reads the light on the target it sees: its median irradiance in view
(**E**, W/m²) and, in an enclosure, the share of it from the walls; its tooltip splits it into
direct, walls and ambient, and gives the print's white and black toward the camera, the veil and
the contrast range (the kernel's light field, computed at the playhead without rendering).

### The camera wall: live preview and rendered frames

**Live preview** draws it in real
time from the scene (an approximation, for orientation); in a laser frame each preview is the
camera's short snap, exposed for its stripe, with the station's light (and the walls' light it makes)
scaled down by the two exposures' ratio, while the 3-D view keeps the target frame's exposure and
draws every stripe. **Rendered** (desktop app) shows the
Blender frame of the cell's dataset at the capture nearest the playhead: the one just generated,
or the one already in the project's `datasets/<cell>` (**Open the cell's rendered dataset** reads
it again after an edit). The bar above the tiles names the dataset and the capture, steps from
capture to capture (◀ ▶), says how far the playhead is from it, and gives the frame's exposure and
gain (from `photometric_report.json`) and the lights and samples it was rendered with. A tile
without a frame says why: the dataset has no such capture, its capture is of another pose (another
program), or that camera was not rendered. **Target frame** and **Laser frame** switch between a
capture's two images. A click on a camera's name shows it alone; **Actual pixels (1:1)** and
**Fit the image** zoom its image.

**Detections** draws the detector's output from `features.json` over the frame: the true pixel of
each point (a cross), the detected one (a dot), the residual between them magnified by the factor
on the bar (×50 by default), a ring around a true point the detector missed and a red dot for a
detection with no true point in view. The tile's header gives the points found against those in
view and their RMS distance from the truth; on a laser frame, the extracted stripe pixels against
the true stripe, with their RMS. If the dataset has a calibration (`calibration.json`, newer than
the ground truth), the header adds each camera's reprojection RMS (`cal`). Everything is labelled
**synthetic render**: the detector's accuracy on renders says nothing of a real camera's images.

**Render** (desktop app) renders the playhead's pose with Blender, as the scene is now, saved or not,
for the camera you pick (or all of them): the target frame, and on a cell with lasers the camera's
laser frame with its own laser only. It then runs the detector on the result. A quick render of one
720 × 540 camera takes about 15 seconds.

It uses the cell's photometric document: the cell's own
(`photometric.json` in its folder) if it has one, else the project's (`photometric*.json`, which
[`etendue station import`](cli.md#station-import) writes) naming the cell's cameras; another can
be chosen by name, and the line under the picker says which is in use and why (see
[Projects](library.md#photometric-documents)). With no document, a **typical camera** is assumed: the
camera's own lens and pixel pitch, an ordinary monochrome sensor, and an automatic exposure. A cell
whose cameras state no lens, or that has no light, gives a plain picture.

Exposure and gain of both frames, and each light's power or whether it is on,
show the document's and the scene's values; a value changed here is marked **override** and
goes back to the document's with ↺. The live preview's exposure follows the target frame's
overrides (their ratio to the document). **Quick** renders 32 samples per pixel at supersampling 1,
**Final** 256 at supersampling 2, the command line's default, at which the render's own noise in
the image is close to white (2.5–3.6× the time of supersampling 1; a 720 × 540 frame in a white
cell about a minute). The render needs Blender at the pinned version; a failure is shown under the
controls. Its files go to the project's `datasets/_preview/<cell>`, apart from the cell's dataset, or
to a temporary folder when no project is open for writing.

**The light, the exposure and the gain show by themselves.** Once a pose is rendered, changing a
light's power or colour, switching it off, or changing the ambient light, the exposure or the gain
updates the image without a render, as a new attempt. It works from the **Render** fold and from the
light's own settings under **Element**. Light adds up, so the render keeps each light's part of the
image apart and the studio weighs them anew. These need **Render** again: anything that moves or
changes size or surface, a light that was off when the pose was rendered, and any light in a cell with
an enclosure, whose walls mix the lights.

### Attempts: change something, compare

Every render is kept as an **attempt**, in the strip under the images: how many of the points the
image shows were found, how far they are from the truth (RMS, in pixels), and what changed since the
attempt before it. An edit does not take the image away; it is marked **before your last change**
until you render again. Click an attempt to show it again; **Compare** puts one beside the attempt
shown, with the settings they differ in over each, and the two images zoom and move together. The last
twelve are kept, until you render another cell.

### The detector's settings

The **Detector** fold sets how the target's points are found. A change detects again in the image
shown, without rendering, and is kept as an attempt of its own; the next render uses it too.
**Defaults** goes back to calibration-rs's own settings.

| Target | Settings |
|---|---|
| Ring grid | **Ring centres** from the fitted ellipses, or photometric: from a fit of the blurred ring pattern, slower, for blurred or faint images; the minimum confidence of a marker. |
| Chessboard, ChArUco, PuzzleBoard | What finds the corners (ChESS or Radon) and what places them, and the detector's thresholds. |
| Marker board, pole | What finds and places the corners. |

These are the settings calibration-rs reads from the `[detector]` section of a dataset's
description, so what works here can be used on real images. The accuracy you see is on
synthetic images: use it to compare set-ups, not to predict a real camera's.

### Blur

The **Blur** fold of the controls panel sets, per camera, how much its images are blurred, and
shows where in the image the blur is large. It answers a question a tilted sensor raises: the
plane in focus is tilted too, so the blur changes across the target. It works in a browser too.

Pick the camera (the one shown alone on the wall is taken) and turn **Blur** on. A camera whose
scene states its optics blurs with them; the values appear as the defaults. For a camera that
states none (a calibrated pinhole, say), switching blur on starts from its pinhole: the focal
length at an IMX174's 5.86 µm pitch, the calibrated tilt, f/2.8, focused on the target. Edit
what you know. These are the fields:

| Field | Meaning |
|---|---|
| floor σ | Blur beyond defocus and diffraction, in px (0 by default). |
| focus distance | From the image plane to the plane in focus, in m. |
| f-number | The aperture: a smaller number blurs more away from focus. |
| entrance pupil | Where the entrance pupil sits relative to the front principal plane, in mm; it sets the pupil magnification. |
| tilt x, tilt y | The sensor's physical tilt, in degrees. |
| focal length, pixel pitch | Only for a camera whose scene states no optics. |

Where the scene states the optics, a value you change is an **override for the blur only**
(marked with a dot, with ↺ to go back); **Reset blur optics to the camera's** drops them all.
Where it does not, the values are the document's own `optics` entry for the camera.

Below the fields the **map** shows the total blur σ, in pixels, over the camera's image of the
cell's first flat target at the playhead's pose, and follows every change at once. A fainter colour is
sharper, a lighter one more blur; the legend runs from 0 to the largest σ over the visible plane
and gives the numbers at both ends and the middle, and the σ range on the target's paper is
written under it. The paper is outlined; what lies off it (the plane around the paper) is
dimmed slightly. The dashed line is the **focus line**, where the plane of best focus meets the
target's plane: the blur is smallest along it. Point at the map, or click to pin a pixel (the
arrow keys move a pinned one; Esc releases it), and the **kernel** at that pixel is drawn
enlarged: the shape of the blur, with the pixel as a cross, the centroid's offset as a dot, and
the principal axes of the blur as lines, and its numbers beside it.

The preview is the kernel's blur model without a render. The settings also reach the renders
started from the studio this session, **Render** and **Generate** with that document:
they are applied over the document's `blur` and `optics` before the render (blur off removes the
camera's entry). They are not written to the file: **Copy JSON** copies the camera's `blur` and
`optics` entries, to keep them in the document, which is what the command line reads. A document that
states no `margin_px` gets a margin as wide as the blur reaches; one that states it is held to it,
and a blur reaching farther is refused by the render, which says what to raise. A cell with no flat target (a pole) has no preview.

### Predicted: what the light lets the detector find

Under **Camera image**, **Predicted** (desktop app) tells without a render what share of a coded ring
grid's markers the detector is expected to find, over every camera and every capture. It follows each
edit of the cell and the values tried in **Render**, usually within a second.

- **Markers found** counts the markers wholly in view. **Weakest capture** is the capture with the
  smallest share, and the bars show every capture's.
- **Centre noise** is what the sensor's noise does to a found ring centre, per axis. Blur,
  distortion and calibration errors are not in it.
- A sentence says what limits the detection: overexposure, a light mirrored in the target, too little
  contrast, or not the light at all but the blur or the viewing angle.
- **Each camera at capture …** lists the levels around a marker, the veil that the target's front
  mirrors, and the blur, at the playhead's capture.
- **Light on the target at capture …** maps the irradiance over the print, from the lights and the
  walls, as you look at it: how even the light is, and where it falls short.

The prediction was fitted on rendered images of coded ring grids, not on photographs, and checked
on a soft light table in an open room and in a white 1 m box lit by narrow strips that face its
ceiling, 6.9 to 40 W of light in all. Outside that range **What the prediction leaves out** says so.
It also says when one of the cell's lights stands in another one's way: the prediction lets light pass
through a light, so it is too bright there. For another target there is no prediction. The rendered
**Found** counts all markers in view, so compare the two as trends.

**Suggest lighting** searches for lights that let the detector find more, in the same cell: the
enclosure, the paint and everything that stands in it stay. It tries ring tables about the rig's axis
and rectangular panels, and keeps them out of the cameras' views, away from the robot at every
capture, and out of each other's way. Under **What it may use** you set the number of lights, the
radius about the rig's axis that stays free, and the power of all lights together. A search takes about half a minute to two minutes;
**Stop** ends it with what it has. Each suggestion shows its share found, its lights, and the
share when the lights are a centimetre off or 10 % brighter or darker. **Apply** replaces
the cell's lights in one step that **Undo** takes back. The prediction is good to about three points,
so a smaller gain in markers found does not count as better. When no light would help, it says so:
look at the blur and the viewing angle instead. Render a suggestion before you build it.

The cameras must stand still and look about the same way.

## Evaluate

**Evaluate** asks how good the measurements from a cell are. **This cell** generates the open cell's
dataset and calibrates it, with the cameras' images beside the 3-D view and one controls panel at the
right (**View**, **Dataset**, **Results**, **Calibrate**); **Real data** looks at real datasets, their
exports and replays.

### Generate a dataset

**Dataset** creates a dataset of the active cell
(desktop app; in a browser the workspace [previews the observations](#in-a-browser)):

| Setting | Meaning |
|---|---|
| Output folder | Where the dataset goes. In a project you can write to, `datasets/<cell>`; for a built-in example, or a scene that is not a file, `Documents/etendue/<name>`; for your own scene, `dataset/` next to it. |
| Render with Blender | Off: the ground truth only (`dataset.json`, `gt.json`). |
| Samples | Render samples per pixel of Blender's render. |
| Supersampling | Blender's render pixels per camera pixel, along each axis; 4 gives converged corner positions. |
| Images | The cell's photometric document, as **Render** finds it (the line under it says which): the camera equation with the document's sensor, exposure and blur, lit by the scene's lights and its ambient light. Or **Picture (no photometry)**: the scene's lights and a white world of radiance 1 (the scene's ambient is not used). Without a document, a picture. |
| Sensor model | For a picture: a sensor model file gives linear raw images with noise and quantisation; none gives sRGB images. The examples that have one select it. See [Rendering](rendering.md#sensor-model). |
| Cameras | Which cameras to render. |
| Render on the CPU | Bit-identical images between runs, and slower. |

The top of the panel shows whether Blender was found and whether its version matches the pin
(see [Troubleshooting](troubleshooting.md#blender)). **Generate** writes the ground truth, renders
every capture (with progress and Blender's log; **Cancel** stops it), and detects the target in
every image. A table then summarises the detection per camera: views kept, corners found, labels
that disagree with the ground truth, and the RMS distance of the detected corners from their true
pixels. A new run starts from an empty dataset: when the output folder already holds one,
**Generate** first says what is there (its views and captures, and when it was written) and runs
only on **Replace**; **Keep it**, or another output folder, keeps it. The files are described in
[Datasets](datasets.md).

The pane on the right compares the detections with the ground truth: the mean offset of the
detected points from the truth (the bias), their scatter about it, and per camera the median and
the 95th percentile of the distance. These measure the detector on these renders; they say
nothing about a real camera's images.

For a ring grid, **Photometric ring centres** takes each marker's centre from calibration-rs's
photometric fit and not from the fitted ellipses, its default
([`etendue detect --ringgrid-centers`](cli.md#detect)). **Detect (ellipse centres)** and **Detect
(photometric centres)** on the right detect again in the same images, without rendering; once
both have run, the pane sets them side by side.

### Calibrate and compare

**Calibrate** calibrates the dataset natively, as
[`etendue calibrate`](cli.md#calibrate) does, and compares every result with the truth.
[Calibration](calibration.md) explains the problems, the noise and the report in full.

- **Observations**: **Exact** (the ground truth's pixels), **With noise** (pixel σ, outliers and
  their σ, dropouts, laser σ, robot rotation and translation σ, a seed and a number of trials),
  or **Detected** (after a render, the detector's corners and stripes).
- **Cameras**: a rig without lasers can be calibrated as a rig, or one camera alone.
- **Target cover**: the cover the calibration models over a covered target, as
  [`--cover-model`](cli.md#calibrate): the dataset's cover with its thickness stated (**Auto**),
  its thickness estimated, or none.
- **Procedure**: either the choice by the dataset's shape (`auto`), or a
  [procedure](calibration.md#procedures) from the library: the project's, the bank's or a
  built-in. **Edit stages** opens it in the procedure editor; an edited procedure runs as it
  stands, and **Save to project** (or **Save to bank**, where the project is read-only) keeps it as
  a library item.

The procedure editor shows the stages in order. Each stage has an id, a workflow and, for a
single-camera workflow, its camera ("Each camera" runs it once per camera). Its options are:

- **Camera model**: the sensor model (as designed, untilted or Scheimpflug) and the parameters held
  fixed, per slot (intrinsics, distortion, tilt). A slot left at **Default** keeps calibration-rs's
  own choice.
- **Starts from**: each estimate's seed, which is the workflow's own initialisation, the datasheet
  values, the truth (simulation only) or an earlier stage's result.
- **Also estimated or held**: only the options that apply to the stage's workflow, each at
  **Default**, **Yes** or **No** (or a value).
- **Solver**: the iteration limit and the robust loss.

Stages can be added, moved and removed. Renaming a stage renames the seeds that name it. The
kernel checks the procedure on every edit, and one that does not check (for example, a seed from a
later stage) lists why and does not run. The Library workspace edits procedure items with the same
editor.

The result shows the workflow, the views and points used, and two badges: on exact observations
**PASS** or **FAIL** against the closed-loop tolerances, otherwise the tolerances "for
reference"; and calibration-rs's own verdict on the result (**Pass**, **Warn** or **Fail**). Its
tabs:

- **Errors**: the table of errors (with several trials, each row's mean, spread and maximum), the
  reprojection error, and a histogram of every point's error.
- **Per view**: the residuals of every view (a capture seen by a camera) of the first trial: its
  points, the RMS of their residuals' lengths and the largest, in pixels. Sort by any column;
  choosing a view shows it in the camera view below, at its capture. There each observed point is
  a dot, coloured by its residual against the run's RMS (green within it, amber up to twice it,
  red beyond); a cross is where the estimate projects it, and the line from the dot is the
  residual, magnified ×1, ×10, ×100 or ×1000. With a render, they are drawn over the dataset's
  image; otherwise over the synthetic view. **Residuals** and **Observations** above the camera
  view switch between them and what the form's observations would be.
- **Parameters** (with noise over two or more trials): every estimated parameter's truth, mean,
  bias, spread (the sample standard deviation over the trials), calibration-rs's predicted σ and
  the ratio std/σ. When the model's noise is the data's, the ratio is near 1; outside 0.7–1.4 it
  is tinted. With few trials the ratio itself is uncertain (about 50 % with 3 trials, 27 % with 8),
  so read it over many. The predicted σ are conditional on the parameters the solve held fixed
  (listed under the table), so a ratio well above 1 can also mean that something held fixed
  carries error. Choosing a camera parameter (intrinsics, distortion, tilt) draws the histogram of
  its trials' values, with the truth dashed, the mean ticked, and the band of the truth ± the
  predicted σ. The hand-eye's rows are errors from the truth in the transform's own frame. See
  [Calibration](calibration.md#the-json-report) for both.
- **Solver**: the procedure that ran and its stages (workflow, cameras, views, points and mean
  reprojection error of each), and calibration-rs's checks behind its verdict: observability,
  convergence, the noise level, the projection σ over the image, how much of the image the
  features cover, outlier views and correlated parameters, each with its value and limit.

**Kept runs.** Every calibration is kept as a run folder: in the project's `runs/` when a project
is open for writing, otherwise in the dataset's own `runs/`. It is named after the dataset, the
time and the observations, for example `closed_loop_ur5e-20261019-181522-noise-s1x8`. The list
below the result shows the dataset's runs, newest first, with what each calibrated from and how
it came out; **Show** brings one back, its 3-D estimate included.

**Beside the truth.** The 3-D view draws the estimate over the truth in the warning colour:
each estimated camera, its laser plane, and the target. A calibration's errors are far too small
to see, so they are exaggerated ×1, ×10, ×100 or ×1000. The camera view below shows, at each
capture, the shown run's residuals (see **Per view** above) or, with **Observations**, what a
calibration with the form's settings observes: a dot for each observed point (an outlier larger,
in red) and a cross for the truth, so a cross without a dot was dropped.

### Real data

Switch **Evaluate** to **Real data** to inspect a real calibration
against its **twin** or preview a photometric replay (see [`etendue real twin`](cli.md#real-twin)
and [Replaying a real calibration](replay.md)).

**Importing private datasets, exports, and scenes.** In the desktop app, click **Import…** (or
**Import…** in **Real data**, also under **File › Import…**) to register:
- a calibration-rs `dataset.toml` (images, robot poses, target),
- a calibration-rs `calibration.json` export (`vcal run` output), or
- a standalone `scene.json` (plus optional `scenario.json`).

Imported entries persist across launches in the app drawer, alongside datasets listed in
`local/datasets.toml` (`kuka_1`, `DS8`) or picked via **Folder…**. Toggle **Preview 3D Rig** to
inspect the reconstructed rig, target, station geometry, and motion poses in the 3-D viewport. Then:
- **Calibrate**: etendue calibrates it with calibration-rs's dataset runner, as
  `etendue real calibrate` does; or
- **calibration-rs export**: **Choose export…** picks calibration-rs's export of a calibration of
  it, such as `vcal run`'s `calibration.json`; the dataset is detected but not calibrated again
  (`real calibrate --export`).

**Twin** runs it, then twins it over the **Twin trials** (seeds from **Seed**), with the progress
of each step (images detected, then trials); **Cancel** stops it. The runs are kept in the
datasets folder under `real/<dataset>/`: the real run in `real/`, the twin in `twin/` with its
`twin_report.json`, the file `etendue real twin` writes, which the workspace shows. **Twinned
before** lists the datasets kept there; choosing one shows its report again.

The report shows the dataset, the workflow, the views used (and the detections left out, with
why), and four tabs:
- **Summary**: the noise the twin was observed with (the level the real residuals imply: pixel σ,
  the laser σ, the robot's rotation and translation σ, and calibration-rs's view scatter), each
  camera's residuals real against twin (RMS and its ratio, whiteness across the image and within
  views, the mean radial residual in four rings), and both calibration-rs verdicts with their
  checks.
- **Parameters**: each parameter's real estimate and σ (or "held fixed"), the twin's σ and its
  scatter over the trials, real σ / twin σ, std / σ, and the real estimate's distance from the
  twin's mean in the twin's std. A ratio outside 0.8–1.25 is tinted. The real σ carry
  calibration-rs's view scatter, so with a view scatter `k` the first ratio is about √k.
- **Per view**: a camera's residual RMS per view, real against twin, as two lines and a table.
- **Residual maps**: each camera's mean residual on an 8 × 6 grid, real beside twin, drawn to one
  scale. Arrows that line up across the image are structure the models miss.

**The planner on these poses** (the right panel) runs the pose planner's check on the dataset's
own poses, as [`etendue real split-half`](cli.md#real-split-half) does: the planner's system σ
(on the twin, with the noise learnt from the real run) against the real σ and a split-half
estimate, overall and per parameter group, with progress and **Cancel**. It is kept as
`real/<dataset>/split_half.json`. Planning new poses for a real cell needs its robot model and
candidate poses, which a dataset does not have.

## In a browser

A build from source runs in a browser ([Installation](installation.md#in-a-browser)). There:
- **Library** (`Components`, `Head Designer`, `Rig Designer`, `Stations & Robots`) and **Cell**
  (the live camera images and the **Motion** dock) work as in the app;
- files are opened with **Open files…** or by dropping them, and saved with **Download scene**;
- projects open in browsers that can open folders (Chrome, Edge);
- **Evaluate ▸ This cell** previews the observations: choose **Exact** or **With noise**, set
  the noise, and step through the captures. It totals the captures, views, points, outliers and
  stripe pixels a calibration with that seed would use. Generating and calibrating need the
  desktop app or the command line.
- **Check _project_…**, **Motion to a folder**, **Real data** (persistent dataset
  import and twinning), the camera wall's **Rendered** frames, **Render** and **Predicted** are the
  desktop app's; per-file
  exports in the File menu work in a browser.

**References:** [Goral et al. 1984](references.md#goral1984).
