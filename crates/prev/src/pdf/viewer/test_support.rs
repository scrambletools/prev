//! What tests of an open document share.

use std::path::Path;
use std::sync::Arc;

use iced::Task;
use iced::futures::{StreamExt, executor::block_on, stream};
use iced_runtime::Action;
use prev_pdf::annotation::{Annotation, Kind, new_id};
use prev_pdf::geometry::Point;
use prev_pdf::pdfium_engine::PdfiumEngine;
use prev_pdf::worker::{DocumentHandle, Opened, RenderPool};

use super::editing::{AgentEdit, EditMessage};
use super::{PdfMessage, PdfViewer};
use crate::pdf::markup;

/// Two blank letter pages.
pub(in crate::pdf) fn blank_pdf() -> Vec<u8> {
    let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
        page,
        page,
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 5\n0000000000 65535 f \n");
    for (index, object) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", pdf.len());
        pdf += &format!("{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let start = pdf.len();
    pdf += &format!("{table}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
    pdf.into_bytes()
}

pub(in crate::pdf) fn open(path: &Path) -> PdfViewer {
    let (handle, opened) = DocumentHandle::open(Arc::new(PdfiumEngine), path.to_owned());
    let Ok(Ok(Opened::Ready(info))) = block_on(opened) else {
        panic!("not opened");
    };
    let mut viewer = PdfViewer::new(handle, info, RenderPool::new(1));
    let task = viewer.schedule();
    settle(&mut viewer, vec![task]);
    viewer
}

/// Runs tasks, and those their answers lead to, until none are left.
pub(super) fn settle(viewer: &mut PdfViewer, tasks: Vec<Task<PdfMessage>>) {
    let mut running = stream::SelectAll::new();
    running.extend(
        tasks
            .into_iter()
            .filter_map(iced_runtime::task::into_stream),
    );
    while let Some(action) = block_on(running.next()) {
        if let Action::Output(message) = action {
            running.extend(iced_runtime::task::into_stream(viewer.update(message)));
        }
    }
}

fn send(viewer: &mut PdfViewer, message: EditMessage) {
    let task = viewer.update(PdfMessage::Editing(message));
    settle(viewer, vec![task]);
}

pub(in crate::pdf) fn draw(viewer: &mut PdfViewer, page: usize, strokes: Vec<Vec<Point>>) {
    let points: Vec<Point> = strokes.iter().flatten().copied().collect();
    let annotation = Annotation::new(new_id(), Kind::Ink(strokes), markup::bounds(&points));
    add(viewer, page, annotation);
}

pub(in crate::pdf) fn add(viewer: &mut PdfViewer, page: usize, annotation: Annotation) {
    let add = AgentEdit::Add { page, annotation };
    send(viewer, EditMessage::Agent(Box::new(add)));
}

/// The strokes of each ink annotation, as the document has them.
pub(in crate::pdf) fn ink(viewer: &PdfViewer, page: usize) -> Vec<Vec<Vec<Point>>> {
    let markup = block_on(viewer.handle.markup(page)).unwrap().unwrap();
    let shown = &viewer.markup[&page].annotations;
    assert_eq!(*shown, markup.annotations, "the viewer shows the document");
    markup
        .annotations
        .into_iter()
        .map(|annotation| match annotation.kind {
            Kind::Ink(strokes) => strokes,
            kind => panic!("not ink: {kind:?}"),
        })
        .collect()
}

pub(in crate::pdf) fn line(y: f32) -> Vec<Point> {
    vec![Point::new(100.0, y), Point::new(300.0, y)]
}
