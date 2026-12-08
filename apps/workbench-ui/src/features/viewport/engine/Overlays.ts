/**
 * AETHER-CAD · Overlays (WP-G3)
 * ============================================================================
 * DOM/SVG annotations drawn over the canvas: measurement leaders + labels and
 * spatial-anchor markers. They are projected from world space on every rendered
 * frame, so they track orbit/pan/zoom without any per-frame React render.
 *
 * Honesty (H17): anchor markers are **read-only** semantic-selection records —
 * they do not drive rebuilds and the HUD says so.
 * ============================================================================
 */

import type * as THREE from "three";
import { projectToScreen, type Vec3Tuple } from "../../../lib/viewportMath";
import type { ViewportMeasurement } from "../types";

/** A read-only anchor marker projected from an anchor's brush centroid. */
export interface OverlayAnchorMarker {
  readonly id: string;
  readonly label: string;
  readonly point: Vec3Tuple;
}

interface MeasurementNode {
  readonly record: ViewportMeasurement;
  readonly lines: SVGLineElement[];
  readonly points: SVGCircleElement[];
  readonly label: HTMLDivElement;
}

interface AnchorNode {
  readonly marker: OverlayAnchorMarker;
  readonly dot: HTMLDivElement;
  readonly label: HTMLDivElement;
}

const LABEL_CLASS =
  "pointer-events-none absolute -translate-x-1/2 -translate-y-[calc(100%+6px)] whitespace-nowrap " +
  "rounded-chip bg-surface-1/95 px-1.5 py-0.5 font-mono text-caption2 text-ink shadow-control " +
  "ring-1 ring-inset ring-border";

const ANCHOR_DOT_CLASS =
  "pointer-events-none absolute h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full " +
  "bg-status-orange ring-2 ring-status-orange/25";

const ANCHOR_LABEL_CLASS =
  "pointer-events-none absolute -translate-x-1/2 whitespace-nowrap font-mono text-caption2 text-status-orange";

/** Projects + positions measurement and anchor annotations. */
export class Overlays {
  private readonly host: HTMLElement;
  private readonly svg: SVGSVGElement;
  private readonly labelLayer: HTMLDivElement;
  private measurements: readonly ViewportMeasurement[] = [];
  private anchors: readonly OverlayAnchorMarker[] = [];
  private measurementNodes: MeasurementNode[] = [];
  private anchorNodes: AnchorNode[] = [];
  private disposed = false;

  constructor(host: HTMLElement) {
    this.host = host;
    this.host.setAttribute("data-testid", "viewport-overlay-layer");
    this.svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    this.svg.setAttribute("class", "pointer-events-none absolute inset-0 h-full w-full");
    this.svg.setAttribute("aria-hidden", "true");
    this.svg.setAttribute("data-testid", "viewport-overlay-lines");
    this.host.appendChild(this.svg);

    this.labelLayer = document.createElement("div");
    this.labelLayer.className = "pointer-events-none absolute inset-0";
    this.labelLayer.setAttribute("data-testid", "viewport-overlay-labels");
    this.host.appendChild(this.labelLayer);
  }

  /** Replace the visible measurement set. */
  setMeasurements(records: readonly ViewportMeasurement[]): void {
    if (this.disposed) return;
    this.measurements = records;
    this.rebuildMeasurementNodes();
  }

  /** Replace the visible anchor markers. */
  setAnchors(markers: readonly OverlayAnchorMarker[]): void {
    if (this.disposed) return;
    this.anchors = markers;
    this.rebuildAnchorNodes();
  }

  /** Project everything for the current camera + viewport size (CSS px). */
  update(camera: THREE.Camera, size: { width: number; height: number }): void {
    if (this.disposed) return;
    if (size.width <= 0 || size.height <= 0) return;
    this.svg.setAttribute("width", String(size.width));
    this.svg.setAttribute("height", String(size.height));
    this.svg.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);

    for (const node of this.measurementNodes) {
      const projected = node.record.points.map((point) =>
        projectToScreen(point, camera, size.width, size.height)
      );
      const lineCount = Math.max(projected.length - 1, 0);
      for (let index = 0; index < node.lines.length; index += 1) {
        const line = node.lines[index];
        const from = projected[index];
        const to = projected[index + 1];
        if (!from || !to || !from.visible || !to.visible || index >= lineCount) {
          line.setAttribute("visibility", "hidden");
          continue;
        }
        line.setAttribute("visibility", "visible");
        line.setAttribute("x1", from.x.toFixed(1));
        line.setAttribute("y1", from.y.toFixed(1));
        line.setAttribute("x2", to.x.toFixed(1));
        line.setAttribute("y2", to.y.toFixed(1));
      }
      for (let index = 0; index < node.points.length; index += 1) {
        const circle = node.points[index];
        const projectedPoint = projected[index];
        if (!projectedPoint || !projectedPoint.visible) {
          circle.setAttribute("visibility", "hidden");
          continue;
        }
        circle.setAttribute("visibility", "visible");
        circle.setAttribute("cx", projectedPoint.x.toFixed(1));
        circle.setAttribute("cy", projectedPoint.y.toFixed(1));
      }
      const anchorPoint = projected.find((point) => point.visible) ?? projected[0];
      if (!anchorPoint || !anchorPoint.visible) {
        node.label.style.display = "none";
      } else {
        node.label.style.display = "";
        node.label.style.left = `${anchorPoint.x.toFixed(1)}px`;
        node.label.style.top = `${anchorPoint.y.toFixed(1)}px`;
      }
    }

    for (const node of this.anchorNodes) {
      const projected = projectToScreen(node.marker.point, camera, size.width, size.height);
      const visible = projected.visible;
      node.dot.style.display = visible ? "" : "none";
      node.label.style.display = visible ? "" : "none";
      if (!visible) continue;
      node.dot.style.left = `${projected.x.toFixed(1)}px`;
      node.dot.style.top = `${projected.y.toFixed(1)}px`;
      node.label.style.left = `${projected.x.toFixed(1)}px`;
      node.label.style.top = `${(projected.y - 6).toFixed(1)}px`;
    }
  }

  /** Remove every overlay node (engine dispose). */
  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.svg.remove();
    this.labelLayer.remove();
    this.measurementNodes = [];
    this.anchorNodes = [];
  }

  /* ======================================================================
   * Internals
   * ==================================================================== */

  private rebuildMeasurementNodes(): void {
    for (const node of this.measurementNodes) {
      node.label.remove();
      for (const line of node.lines) line.remove();
      for (const point of node.points) point.remove();
    }
    this.measurementNodes = [];

    for (const record of this.measurements) {
      const lines: SVGLineElement[] = [];
      const legCount = Math.max(record.points.length - 1, 1);
      for (let index = 0; index < legCount; index += 1) {
        const line = document.createElementNS("http://www.w3.org/2000/svg", "line");
        line.setAttribute("class", "stroke-accent");
        line.setAttribute("stroke-width", "1.25");
        line.setAttribute("stroke-dasharray", "4 3");
        line.setAttribute("stroke-linecap", "round");
        line.setAttribute("data-measurement-id", record.id);
        this.svg.appendChild(line);
        lines.push(line);
      }
      const points: SVGCircleElement[] = [];
      for (const point of record.points) {
        void point;
        const marker = document.createElementNS("http://www.w3.org/2000/svg", "circle");
        marker.setAttribute("class", "fill-accent");
        marker.setAttribute("r", "2.5");
        marker.setAttribute("data-measurement-point", record.id);
        this.svg.appendChild(marker);
        points.push(marker);
      }
      const label = document.createElement("div");
      label.className = LABEL_CLASS;
      label.setAttribute("data-testid", "viewport-measurement-label");
      label.setAttribute("data-measurement-id", record.id);
      label.textContent = record.label;
      this.labelLayer.appendChild(label);
      this.measurementNodes.push({ record, lines, points, label });
    }
  }

  private rebuildAnchorNodes(): void {
    for (const node of this.anchorNodes) {
      node.dot.remove();
      node.label.remove();
    }
    this.anchorNodes = [];
    for (const marker of this.anchors) {
      const dot = document.createElement("div");
      dot.className = ANCHOR_DOT_CLASS;
      dot.setAttribute("data-testid", "viewport-anchor-marker");
      dot.setAttribute("title", marker.label);
      this.labelLayer.appendChild(dot);
      const label = document.createElement("div");
      label.className = ANCHOR_LABEL_CLASS;
      label.textContent = marker.label;
      this.labelLayer.appendChild(label);
      this.anchorNodes.push({ marker, dot, label });
    }
  }
}
