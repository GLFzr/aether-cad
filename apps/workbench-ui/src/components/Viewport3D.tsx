import React, { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { formatLengthMm, formatVolume } from "../lib/format";
import {
  createDisposalRegistry,
  resolveMeshSource,
  scalePositionsForGrowth,
  type RenderMeshArrays,
} from "../lib/meshSource";
import { synthesizeSemanticSelector } from "../lib/semanticSelector";
import { useCadStore } from "../store/cadStore";

/** Upload a decoded typed array straight into three.js (zero per-vertex JS objects). */
function toBufferAttribute(
  values: Float32Array | number[],
  itemSize: number
): THREE.BufferAttribute {
  if (values instanceof Float32Array) {
    return new THREE.BufferAttribute(values, itemSize);
  }
  return new THREE.Float32BufferAttribute(values, itemSize);
}

/** Index buffers keep their native `Uint32Array` so nothing is copied per triangle. */
function toIndexAttribute(
  values: Float32Array | number[] | Uint32Array
): THREE.BufferAttribute {
  if (values instanceof Uint32Array) {
    return new THREE.BufferAttribute(values, 1);
  }
  return new THREE.Uint32BufferAttribute(Array.from(values), 1);
}

/** Build a `BufferGeometry` from either the binary packet or the JSON fallback arrays. */
function buildSolidGeometry(
  arrays: RenderMeshArrays,
  growthProgress: number
): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute(
    "position",
    toBufferAttribute(scalePositionsForGrowth(arrays.positions, growthProgress), 3)
  );
  geometry.setAttribute("normal", toBufferAttribute(arrays.normals, 3));
  geometry.setIndex(toIndexAttribute(arrays.indices));
  // The kernel already ships normals, but recomputing keeps the historical shading
  // identical for both geometry paths (binary and JSON).
  geometry.computeVertexNormals();
  return geometry;
}

export const Viewport3D: React.FC = () => {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const {
    steps,
    activeStepIndex,
    growthProgress,
    showGhostVolumes,
    showZebraStripes,
    sectionCutZ,
    hoveredFaceId,
    selectedFaceIds,
    spatialAnchors,
    sketchMode,
    activeDecodedMesh,
    activeDecodedMeshStepIndex,
    meshLoading,
    meshLoadError,
    loadBinaryMeshForStep,
    refreshSpatialAnchors,
    setHoveredFaceId,
    toggleSelectedFaceId,
    addSpatialAnchor,
  } = useCadStore();

  const [brushPts, setBrushPts] = useState<[number, number, number][]>([]);
  const isBrushingRef = useRef(false);
  const orbitDragRef = useRef<{
    active: boolean;
    mode: "orbit" | "pan";
    startX: number;
    startY: number;
    lastX: number;
    lastY: number;
    moved: boolean;
  }>({ active: false, mode: "orbit", startX: 0, startY: 0, lastX: 0, lastY: 0, moved: false });
  const orbitStateRef = useRef({
    radius: 250,
    theta: -0.78,
    phi: 0.98,
    target: new THREE.Vector3(60, 40, 25),
  });

  const rendererRef = useRef<THREE.WebGLRenderer | null>(null);
  const sceneRef = useRef<THREE.Scene | null>(null);
  const cameraRef = useRef<THREE.PerspectiveCamera | null>(null);
  const mainMeshRef = useRef<THREE.Mesh | null>(null);
  const raycasterRef = useRef(new THREE.Raycaster());
  /** Per-triangle face ids of the geometry currently in `mainMeshRef`. */
  const meshFaceIdsRef = useRef<Float32Array | number[] | Uint32Array | null>(null);

  const activeStep = steps[activeStepIndex];
  // Only reuse the decoded packet when it belongs to the step currently on screen.
  const decodedForActiveStep =
    activeDecodedMeshStepIndex === activeStepIndex ? activeDecodedMesh : null;

  // Pull the kernel-owned @SpatialAnchor list once when the viewport loads, so anchors
  // registered by an earlier session show up merged (by anchor_id) instead of a fresh empty
  // list. No-op in mock mode: the store never touches the network there.
  useEffect(() => {
    void refreshSpatialAnchors();
  }, [refreshSpatialAnchors]);

  // Pull the zero-copy packet for the step the user selected. No-op in mock mode,
  // and the viewport keeps rendering the JSON tessellation until it arrives.
  useEffect(() => {
    if (!activeStep) return;
    void loadBinaryMeshForStep(activeStepIndex);
  }, [activeStep, activeStepIndex, loadBinaryMeshForStep]);

  const syncCamera = () => {
    const cam = cameraRef.current;
    const renderer = rendererRef.current;
    const scene = sceneRef.current;
    if (!cam) return;
    const o = orbitStateRef.current;
    if (sketchMode) {
      cam.position.set(o.target.x, o.target.y, o.target.z + o.radius);
      cam.up.set(0, 1, 0);
    } else {
      const sp = Math.sin(o.phi);
      cam.position.set(
        o.target.x + o.radius * sp * Math.cos(o.theta),
        o.target.y + o.radius * sp * Math.sin(o.theta),
        o.target.z + o.radius * Math.cos(o.phi)
      );
      cam.up.set(0, 0, 1);
    }
    cam.lookAt(o.target);
    if (renderer && scene) {
      renderer.render(scene, cam);
    }
  };

  useEffect(() => {
    const container = mountRef.current;
    if (!container) return;

    const width = container.clientWidth || 720;
    const height = container.clientHeight || 480;

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0b1120);

    const camera = new THREE.PerspectiveCamera(42, width / height, 0.5, 2500);
    cameraRef.current = camera;
    sceneRef.current = scene;

    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setSize(width, height);
    renderer.localClippingEnabled = true;
    rendererRef.current = renderer;
    container.innerHTML = "";
    container.appendChild(renderer.domElement);

    const grid = new THREE.GridHelper(300, 30, 0x334155, 0x1e293b);
    grid.rotation.x = Math.PI / 2;
    scene.add(grid);

    const axes = new THREE.AxesHelper(65);
    scene.add(axes);

    const dirLight1 = new THREE.DirectionalLight(0xffffff, 1.35);
    dirLight1.position.set(120, -100, 200);
    scene.add(dirLight1);
    scene.add(new THREE.AmbientLight(0x94a3b8, 0.55));

    const clipPlane = new THREE.Plane(new THREE.Vector3(0, 0, -1), sectionCutZ);
    mainMeshRef.current = null;
    meshFaceIdsRef.current = null;

    // Resolve once per rebuild: the binary packet when it matches this step,
    // otherwise the JSON tessellation from `/api/evaluate` (the fallback).
    const meshSource = resolveMeshSource(activeStep, decodedForActiveStep);

    // Every GPU resource created for this scene generation is tracked so the
    // cleanup below can release it on the next step switch (no leak per switch).
    const resources = createDisposalRegistry();

    if (meshSource) {
      const geom = resources.track(buildSolidGeometry(meshSource.main, growthProgress));
      meshFaceIdsRef.current = meshSource.main.triangleFaceIds;

      const mat = resources.track(
        new THREE.MeshStandardMaterial({
          color: showZebraStripes
            ? 0xe2e8f0
            : hoveredFaceId !== null
            ? 0x22d3ee
            : selectedFaceIds.length > 0
            ? 0xf59e0b
            : 0x94a3b8,
          metalness: showZebraStripes ? 0.9 : 0.45,
          roughness: showZebraStripes ? 0.1 : 0.35,
          wireframe: showZebraStripes,
          clippingPlanes: [clipPlane],
        })
      );
      const mesh = new THREE.Mesh(geom, mat);
      mainMeshRef.current = mesh;
      scene.add(mesh);

      const ep = meshSource.main.edgePolylines;
      if (ep.length >= 7) {
        const segmentCount = Math.floor(ep.length / 7);
        const linePts = new Float32Array(segmentCount * 6);
        for (let i = 0, o = 0; o < linePts.length; i += 7, o += 6) {
          linePts[o] = ep[i];
          linePts[o + 1] = ep[i + 1];
          linePts[o + 2] = ep[i + 2] * Math.max(0.1, growthProgress);
          linePts[o + 3] = ep[i + 3];
          linePts[o + 4] = ep[i + 4];
          linePts[o + 5] = ep[i + 5] * Math.max(0.1, growthProgress);
        }
        const lg = resources.track(new THREE.BufferGeometry());
        lg.setAttribute("position", new THREE.BufferAttribute(linePts, 3));
        const lines = new THREE.LineSegments(
          lg,
          resources.track(new THREE.LineBasicMaterial({ color: 0x0f172a }))
        );
        scene.add(lines);
      }

      if (showGhostVolumes && meshSource.ghost) {
        const gGeom = resources.track(buildSolidGeometry(meshSource.ghost, growthProgress));
        const gMat = resources.track(
          new THREE.MeshStandardMaterial({
            color: 0xf43f5e,
            transparent: true,
            opacity: 0.45,
            depthWrite: false,
          })
        );
        scene.add(new THREE.Mesh(gGeom, gMat));
      }
    }

    syncCamera();
    return () => {
      mainMeshRef.current = null;
      meshFaceIdsRef.current = null;
      // Release the previous step's buffers before the renderer goes away.
      resources.disposeAll();
      renderer.dispose();
    };
  }, [
    activeStep,
    decodedForActiveStep,
    growthProgress,
    showGhostVolumes,
    showZebraStripes,
    sectionCutZ,
    hoveredFaceId,
    selectedFaceIds,
    sketchMode,
  ]);

  const pickAtEvent = (
    e: React.PointerEvent
  ): { faceId: number | null; point: [number, number, number] | null } => {
    const container = mountRef.current;
    const cam = cameraRef.current;
    const mesh = mainMeshRef.current;
    if (!container || !cam || !mesh || !activeStep) {
      return { faceId: null, point: null };
    }
    const rect = container.getBoundingClientRect();
    const ndc = new THREE.Vector2(
      ((e.clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1,
      -((e.clientY - rect.top) / Math.max(1, rect.height)) * 2 + 1
    );
    raycasterRef.current.setFromCamera(ndc, cam);
    const hits = raycasterRef.current.intersectObject(mesh, false);
    if (hits.length === 0) {
      return { faceId: null, point: null };
    }
    const hit = hits[0];
    const triIdx = hit.faceIndex ?? -1;
    // Face ids come from whichever geometry path actually built this mesh.
    const triMap = meshFaceIdsRef.current ?? activeStep.main_solid_mesh.triangle_face_ids;
    const faceId =
      triIdx >= 0 && triIdx < triMap.length
        ? triMap[triIdx]
        : activeStep.faces[0]?.face_id ?? null;
    return {
      faceId,
      point: [hit.point.x, hit.point.y, hit.point.z],
    };
  };

  const handlePointerDown = (e: React.PointerEvent) => {
    if (e.altKey) {
      isBrushingRef.current = true;
      const picked = pickAtEvent(e);
      const pt = picked.point ?? [e.nativeEvent.offsetX * 0.25, e.nativeEvent.offsetY * 0.25, 50];
      setBrushPts([pt]);
      return;
    }
    orbitDragRef.current = {
      active: true,
      mode: e.shiftKey || e.button === 1 ? "pan" : "orbit",
      startX: e.clientX,
      startY: e.clientY,
      lastX: e.clientX,
      lastY: e.clientY,
      moved: false,
    };
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    if (isBrushingRef.current) {
      const picked = pickAtEvent(e);
      const pt = picked.point ?? [e.nativeEvent.offsetX * 0.25, e.nativeEvent.offsetY * 0.25, 50];
      setBrushPts((prev) => [...prev, pt]);
      return;
    }
    const drag = orbitDragRef.current;
    if (drag.active) {
      const dx = e.clientX - drag.lastX;
      const dy = e.clientY - drag.lastY;
      drag.lastX = e.clientX;
      drag.lastY = e.clientY;
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) > 3) {
        drag.moved = true;
      }
      if (drag.mode === "orbit" && !sketchMode) {
        orbitStateRef.current.theta -= dx * 0.008;
        orbitStateRef.current.phi = Math.max(
          0.12,
          Math.min(Math.PI - 0.12, orbitStateRef.current.phi - dy * 0.008)
        );
      } else {
        const scale = orbitStateRef.current.radius * 0.002;
        orbitStateRef.current.target.x -= dx * scale;
        orbitStateRef.current.target.y += dy * scale;
      }
      syncCamera();
      return;
    }
    const picked = pickAtEvent(e);
    if (picked.faceId !== null) {
      setHoveredFaceId(picked.faceId);
    } else if (activeStep?.faces[0]) {
      setHoveredFaceId(activeStep.faces[0].face_id);
    }
  };

  const handlePointerUp = (e: React.PointerEvent) => {
    if (orbitDragRef.current.active) {
      const wasClick = !orbitDragRef.current.moved;
      orbitDragRef.current.active = false;
      if (wasClick && activeStep) {
        const picked = pickAtEvent(e);
        const fid = picked.faceId ?? activeStep.faces[0]?.face_id;
        if (fid !== undefined && fid !== null) {
          toggleSelectedFaceId(fid);
        }
      }
    }
    if (isBrushingRef.current && brushPts.length > 0 && activeStep) {
      isBrushingRef.current = false;
      const picked = pickAtEvent(e);
      const f =
        activeStep.faces.find((fc) => fc.face_id === picked.faceId) ??
        activeStep.faces[0] ?? {
          face_id: 1,
          normal: [0, 0, 1] as [number, number, number],
          provenance_feature: activeStep.feature_name,
        };
      const anchorIdx = spatialAnchors.length + 1;
      const selector = synthesizeSemanticSelector(
        f.face_id,
        f.normal,
        f.provenance_feature
      );
      // Server-first in live mode: the store POSTs to /api/anchors and only keeps the
      // anchor the kernel confirms. Mock mode stays local and network-free.
      void addSpatialAnchor({
        anchor_id: `@SpatialAnchor_${String(anchorIdx).padStart(2, "0")}`,
        target_feature_name: f.provenance_feature,
        picked_face_ids: [f.face_id],
        picked_edge_ids: [],
        brush_stroke_world_pts: brushPts,
        local_normal: f.normal,
        inferred_semantic_selector: selector,
        user_prompt_note: "3D Laser Brush Selection",
      });
      setBrushPts([]);
    }
  };

  const handleWheel = (e: React.WheelEvent) => {
    const factor = e.deltaY > 0 ? 1.1 : 0.91;
    orbitStateRef.current.radius = Math.max(
      40,
      Math.min(1200, orbitStateRef.current.radius * factor)
    );
    syncCamera();
  };

  return (
    <div className="relative h-full w-full overflow-hidden bg-slate-950 select-none">
      <div
        ref={mountRef}
        className="h-full w-full cursor-crosshair"
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onWheel={handleWheel}
        onPointerLeave={() => {
          orbitDragRef.current.active = false;
          setHoveredFaceId(null);
        }}
      />
      {/* Animated Dimension Leader Overlay */}
      {activeStep && (
        <div className="pointer-events-none absolute top-3 left-3 rounded border border-cyan-500/40 bg-slate-900/80 px-3 py-1.5 font-mono text-xs text-cyan-300 backdrop-blur">
          <div>
            Step #{activeStep.step_index + 1}: {activeStep.feature_name} ({activeStep.op_kind})
          </div>
          <div className="text-slate-300">
            Z-Height:{" "}
            {formatLengthMm(
              (activeStep.bbox_max_mm[2] - activeStep.bbox_min_mm[2]) * growthProgress
            )}{" "}
            | Vol: {formatVolume(activeStep.volume_after_mm3)}
          </div>
          {activeStep.healing_warning && (
            <div className="mt-1 text-amber-400">
              ⚠ Self-Healed: {formatLengthMm(activeStep.healing_warning.requested_value_mm)} →{" "}
              {formatLengthMm(activeStep.healing_warning.fallback_value_mm)}
            </div>
          )}
        </div>
      )}
      <div className="pointer-events-none absolute bottom-3 right-3 rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-slate-400">
        {sketchMode
          ? "2D Sketch View | Shift+Drag: Pan | Wheel: Zoom"
          : "Drag: Orbit | Shift+Drag: Pan | Wheel: Zoom | Alt+Drag: Laser Brush | Click: Pick Face"}
      </div>
      {/* Binary-mesh transport state; the JSON tessellation remains the fallback. */}
      {meshLoading && (
        <div
          data-testid="mesh-loading"
          className="pointer-events-none absolute bottom-3 left-3 rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-cyan-300"
        >
          Streaming binary mesh…
        </div>
      )}
      {!meshLoading && meshLoadError && (
        <div
          data-testid="mesh-fallback-warning"
          className="pointer-events-none absolute bottom-3 left-3 max-w-[60%] truncate rounded bg-slate-900/70 px-2.5 py-1 font-mono text-[11px] text-amber-400"
          title={meshLoadError}
        >
          Binary mesh unavailable — rendering JSON fallback
        </div>
      )}
    </div>
  );
};
