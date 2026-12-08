import React, { useState } from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Table, type TableSort } from "./Table";
import { Dialog } from "./Dialog";

interface Row {
  id: string;
  name: string;
  value: number;
}

const ROWS: Row[] = [
  { id: "f1", name: "box", value: 12 },
  { id: "f2", name: "hole", value: 3.2 },
];

describe("Table", () => {
  it("renders sortable headers with aria-sort and reports sort changes", () => {
    const onSortChange = vi.fn();
    const { rerender } = render(
      <Table
        ariaLabel="参数表"
        rows={ROWS}
        getRowId={(row) => row.id}
        sort={null}
        onSortChange={onSortChange}
        columns={[
          { id: "name", header: "名称", sortable: true, render: (row) => row.name },
          {
            id: "value",
            header: "值",
            align: "right",
            render: (row) => row.value,
          },
        ]}
      />
    );

    const header = screen.getByRole("columnheader", { name: /名称/ });
    expect(header.getAttribute("aria-sort")).toBe("none");
    expect(screen.getByRole("table")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: /名称/ }));
    expect(onSortChange).toHaveBeenCalledWith({ columnId: "name", direction: "asc" });

    const sort: TableSort = { columnId: "name", direction: "desc" };
    rerender(
      <Table
        ariaLabel="参数表"
        rows={ROWS}
        getRowId={(row) => row.id}
        sort={sort}
        onSortChange={onSortChange}
        columns={[
          { id: "name", header: "名称", sortable: true, render: (row) => row.name },
          { id: "value", header: "值", align: "right", render: (row) => row.value },
        ]}
      />
    );
    expect(screen.getByRole("columnheader", { name: /名称/ }).getAttribute("aria-sort")).toBe(
      "descending"
    );
  });

  it("selects a row with the keyboard and exposes the empty state", () => {
    const onRowSelect = vi.fn();
    const { rerender } = render(
      <Table
        ariaLabel="特征表"
        rows={ROWS}
        getRowId={(row) => row.id}
        onRowSelect={onRowSelect}
        selectedRowId="f2"
        columns={[{ id: "name", header: "名称", render: (row) => row.name }]}
      />
    );

    const rows = screen.getAllByRole("row");
    // header + 2 body rows
    expect(rows).toHaveLength(3);
    expect(screen.getByText("hole").closest("tr")?.getAttribute("data-selected")).toBe("true");

    const firstBodyRow = rows[1];
    expect(firstBodyRow.tabIndex).toBe(0);
    fireEvent.keyDown(firstBodyRow, { key: "Enter" });
    expect(onRowSelect).toHaveBeenCalledWith(ROWS[0]);

    rerender(
      <Table
        ariaLabel="特征表"
        rows={[] as Row[]}
        getRowId={(row) => row.id}
        columns={[{ id: "name", header: "名称", render: (row) => row.name }]}
        emptyState={<span>没有特征</span>}
      />
    );
    expect(screen.getByText("没有特征")).toBeTruthy();
  });
});

describe("Dialog", () => {
  function Harness() {
    const [open, setOpen] = useState(false);
    return (
      <>
        <button type="button" onClick={() => setOpen(true)}>
          open
        </button>
        <Dialog open={open} onClose={() => setOpen(false)} title="删除特征" description="不可撤销">
          <div>dialog body</div>
        </Dialog>
      </>
    );
  }

  it("is a modal dialog with a label, closes on Escape and restores focus", () => {
    render(<Harness />);
    const trigger = screen.getByRole("button", { name: "open" });
    trigger.focus();
    fireEvent.click(trigger);

    const dialog = screen.getByRole("dialog");
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(dialog.getAttribute("aria-labelledby")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "删除特征" })).toBeTruthy();
    // focus moved inside the dialog
    expect(dialog.contains(document.activeElement)).toBe(true);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it("renders nothing while closed", () => {
    render(
      <Dialog open={false} onClose={() => undefined} title="hidden">
        body
      </Dialog>
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
