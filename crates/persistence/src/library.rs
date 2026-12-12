//! Read-side queries for books and chapters.

use rusqlite::{params, OptionalExtension};
use sonovia_domain::{
    BookId, BookRecord, ChapterId, ChapterMeta, DocumentFormat, LibraryStore, StoreError,
    StoreResult,
};

use crate::row::to_usize;
use crate::schema;
use crate::store::SqliteStore;

type ChapterRow = (i64, i64, String, String, i64);

impl LibraryStore for SqliteStore {
    fn books(&self) -> StoreResult<Vec<BookRecord>> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare(
                "SELECT path, format, title, authors, language, publisher
                 FROM books ORDER BY title IS NULL, title, path",
            )
            .map_err(|error| schema::storage("prepare book list", error))?;
        let rows = statement
            .query_map([], raw_book)
            .map_err(|error| schema::storage("query books", error))?;

        let mut books = Vec::new();
        for row in rows {
            let row = row.map_err(|error| schema::storage("read book", error))?;
            books.push(book_from_row(row)?);
        }
        Ok(books)
    }

    fn book_id(&self, path: &str) -> StoreResult<Option<BookId>> {
        let connection = self.connection()?;
        let id: Option<i64> = connection
            .query_row("SELECT id FROM books WHERE path = ?1", [path], |row| {
                row.get(0)
            })
            .optional()
            .map_err(|error| schema::storage("find book", error))?;
        Ok(id.map(BookId::new))
    }

    fn book(&self, book: BookId) -> StoreResult<BookRecord> {
        let connection = self.connection()?;
        let record: Option<BookRow> = connection
            .query_row(
                "SELECT path, format, title, authors, language, publisher
                 FROM books WHERE id = ?1",
                [book.get()],
                raw_book,
            )
            .optional()
            .map_err(|error| schema::storage("read book", error))?;

        let (path, format, title, authors, language, publisher) =
            record.ok_or(StoreError::NotFound {
                entity: "book",
                id: book.get(),
            })?;
        book_from_row((path, format, title, authors, language, publisher))
    }

    fn chapters(&self, book: BookId) -> StoreResult<Vec<ChapterMeta>> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare(
                "SELECT id, chapter_index, parser_id, title, level
                 FROM chapters WHERE book_id = ?1 ORDER BY chapter_index",
            )
            .map_err(|error| schema::storage("prepare chapter list", error))?;
        let rows = statement
            .query_map([book.get()], raw_chapter)
            .map_err(|error| schema::storage("query chapters", error))?;

        let mut chapters = Vec::new();
        for row in rows {
            let row = row.map_err(|error| schema::storage("read chapter", error))?;
            chapters.push(chapter_from_row(row)?);
        }
        Ok(chapters)
    }

    fn chapter(&self, book: BookId, index: usize) -> StoreResult<Option<ChapterMeta>> {
        let index = crate::row::to_i64("chapter index", index)?;
        let connection = self.connection()?;
        let row: Option<ChapterRow> = connection
            .query_row(
                "SELECT id, chapter_index, parser_id, title, level
                 FROM chapters WHERE book_id = ?1 AND chapter_index = ?2",
                params![book.get(), index],
                raw_chapter,
            )
            .optional()
            .map_err(|error| schema::storage("find chapter", error))?;
        row.map(chapter_from_row).transpose()
    }
}

type BookRow = (
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
);

fn raw_book(row: &rusqlite::Row<'_>) -> rusqlite::Result<BookRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

fn book_from_row(row: BookRow) -> StoreResult<BookRecord> {
    let (path, format, title, authors, language, publisher) = row;
    let format = DocumentFormat::parse(&format).ok_or_else(|| StoreError::Storage {
        context: "read book format",
        reason: format!("unknown format {format:?}"),
    })?;
    let authors: Vec<String> =
        serde_json::from_str(&authors).map_err(|error| schema::storage("decode authors", error))?;
    Ok(BookRecord {
        path,
        format,
        title,
        authors,
        language,
        publisher,
    })
}

fn raw_chapter(row: &rusqlite::Row<'_>) -> rusqlite::Result<ChapterRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn chapter_from_row(row: ChapterRow) -> StoreResult<ChapterMeta> {
    let (id, index, parser_id, title, level) = row;
    Ok(ChapterMeta {
        id: ChapterId::new(id),
        index: to_usize("chapter index", index)?,
        parser_id,
        title,
        level: u8::try_from(level).map_err(|_| StoreError::Storage {
            context: "read chapter level",
            reason: format!("level {level} does not fit in u8"),
        })?,
    })
}
