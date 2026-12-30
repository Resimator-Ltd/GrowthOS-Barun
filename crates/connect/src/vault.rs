//! The vault: keys and tokens of the owner, which go in once and never come back (R-19, D4).
//!
//! Each value is encrypted with a data key of its own, and that key with the master key, which lives in a file
//! outside the database (F70). What was encrypted for one place does not open in another one.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use growthos_domain::{ProviderId, SecretId, WorkspaceId};
use growthos_store::{self as store, Store, Work};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use sqlx::Row;
use sqlx::postgres::PgRow;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

/// Far above the length of any key of a service, in bytes.
const LONGEST: usize = 1_000;
/// How long a key is, in bytes.
const KEY: usize = 32;
/// A master key begins like this in its file, so that another file is not taken for one.
const MARK: &str = "growthos-master-key:";
/// How long such a file is, without the end of the line.
const WRITTEN: usize = MARK.len() + 2 * KEY;
/// What the row that proves the master key holds. It is no secret.
const CHECK: &str = "This row tells whether the master key is the right one.";

/// A key or a token. It cannot be printed, logged, copied or turned into an answer, and only this crate can
/// read it. It is wiped from memory when it is dropped, but not what `ring` works out from a key while it encrypts.
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// From what the owner typed.
    #[must_use]
    pub fn new(typed: String) -> Self {
        Self(Zeroizing::new(typed))
    }

    /// From a field where the owner pasted it. Whoever copies a key often takes a space or the end of the line along.
    /// Nothing when it is empty, or longer than any key.
    #[must_use]
    pub fn pasted(typed: String) -> Option<Self> {
        let mut typed = Zeroizing::new(typed);
        let end = typed.trim_end().len();
        typed.truncate(end);
        let start = typed.len() - typed.trim_start().len();
        typed.drain(..start);
        (1..=LONGEST).contains(&typed.len()).then_some(Self(typed))
    }

    pub(crate) fn read(&self) -> &str {
        &self.0
    }
}

/// Whose secret it is. Only for the same one does it open again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Provider(ProviderId),
}

/// What a row is, as it is stored, and whose.
#[derive(Clone, Copy)]
enum Kind {
    Check,
    Of(Of),
}

impl Kind {
    const fn stored(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Of(Of::Provider(_)) => "provider_key",
        }
    }

    fn whose(self) -> Uuid {
        match self {
            Self::Check => Uuid::nil(),
            Self::Of(Of::Provider(id)) => id.into(),
        }
    }
}

/// Why the vault did not do what was asked. None of these says anything about a secret.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] store::Error),
    /// The master key in use is not the one that the secrets were encrypted with.
    #[error("this is not the master key of this database")]
    WrongKey,
    /// The value was changed, or belongs somewhere else.
    #[error("a secret does not open here")]
    Closed,
    /// The system gave no random numbers, or the encryption refused.
    #[error("nothing could be encrypted")]
    NotEncrypted,
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Store(error.into())
    }
}

/// What is wrong with the file of the master key. It never tells what is in it.
#[derive(Debug, thiserror::Error)]
pub enum BadFile {
    #[error("the file of the master key cannot be used: {0}")]
    Io(#[from] io::Error),
    #[error(
        "others than its owner may use the file of the master key. Allow only the owner, as with chmod 600"
    )]
    OpenToOthers,
    #[error("the file holds no master key")]
    NoKey,
    #[error("the system gave no random numbers")]
    NoRandom,
}

/// A key in one place of memory. Whoever it is handed on to gets no copy of it.
type Key = Box<Zeroizing<[u8; KEY]>>;

fn no_key_yet() -> Key {
    Box::new(Zeroizing::new([0; KEY]))
}

/// The key that opens all the others.
pub struct Vault {
    master: Key,
}

impl Vault {
    /// Reads the master key from its file.
    ///
    /// # Errors
    ///
    /// The file cannot be read, others may read it, or it holds something else.
    pub fn from_file(path: &Path) -> Result<Self, BadFile> {
        // Before it is opened, because a pipe would let the program wait for ever.
        if !fs::metadata(path)?.is_file() {
            return Err(BadFile::NoKey);
        }
        let mut file = File::open(path)?;
        let about = file.metadata()?;
        if about.mode() & 0o077 != 0 {
            return Err(BadFile::OpenToOthers);
        }
        // One place of a fixed size, so that no part of the key is left behind in another one.
        let mut text = Zeroizing::new([0_u8; WRITTEN + 3]);
        let mut length = 0;
        while length < text.len() {
            match file.read(&mut text[length..])? {
                0 => break,
                more => length += more,
            }
        }
        let written = text[..length].trim_ascii_end();
        let digits = written
            .strip_prefix(MARK.as_bytes())
            .filter(|digits| digits.len() == 2 * KEY)
            .ok_or(BadFile::NoKey)?;
        let mut master = no_key_yet();
        for (byte, pair) in master.iter_mut().zip(digits.as_chunks::<2>().0) {
            *byte = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Ok(Self { master })
    }

    /// A master key that nobody keeps. For tests only.
    ///
    /// # Errors
    ///
    /// The system gave no random numbers.
    #[cfg(feature = "testing")]
    pub fn for_test() -> Result<Self, BadFile> {
        let mut master = no_key_yet();
        let random = SystemRandom::new();
        random
            .fill(&mut master[..])
            .map_err(|_| BadFile::NoRandom)?;
        Ok(Self { master })
    }

    /// Whether this is the master key of the workspace. The first one that asks makes it so. In a new database that
    /// has no workspace yet there is nothing to compare it with.
    ///
    /// # Errors
    ///
    /// [`Error::WrongKey`] when it is not. Nothing was changed then.
    pub async fn check(&self, store: &Store, workspace: WorkspaceId) -> Result<(), Error> {
        let mut work = store.begin(workspace).await?;
        let known: bool = sqlx::query_scalar("select exists (select from app.workspaces)")
            .fetch_one(work.connection())
            .await?;
        if known {
            self.version(&mut work).await?;
            work.commit().await?;
        }
        Ok(())
    }

    /// Stores a secret. Saved together with the rest of `work`.
    ///
    /// # Errors
    ///
    /// The master key was changed meanwhile, or the database refuses.
    pub async fn store(&self, work: &mut Work, of: Of, secret: &Secret) -> Result<SecretId, Error> {
        let version = self.version(work).await?;
        let id = Uuid::now_v7();
        self.add(work, (id, Kind::Of(of)), version, secret).await?;
        Ok(id.into())
    }

    /// Opens a secret again. Nothing when there is none with this id.
    ///
    /// # Errors
    ///
    /// [`Error::Closed`] when it is of somebody else, or was changed.
    pub async fn open(
        &self,
        work: &mut Work,
        id: SecretId,
        of: Of,
    ) -> Result<Option<Secret>, Error> {
        let id = Uuid::from(id);
        let row = sqlx::query("select ciphertext, data_key_wrapped from app.secrets where id = $1")
            .bind(id)
            .fetch_optional(work.connection())
            .await?;
        let Some(row) = row else { return Ok(None) };
        self.unseal(work, &row, (id, Kind::Of(of))).await.map(Some)
    }

    /// Deletes a secret for good. Says whether there was one.
    ///
    /// # Errors
    ///
    /// The database refuses, for example while something still uses it.
    pub async fn forget(work: &mut Work, id: SecretId) -> Result<bool, Error> {
        let gone = sqlx::query("delete from app.secrets where id = $1 and kind <> 'check'")
            .bind(Uuid::from(id))
            .execute(work.connection())
            .await?;
        Ok(gone.rows_affected() == 1)
    }

    /// Which master key this is, counted from 1. Holds it until `work` ends, so that no other one takes its
    /// place meanwhile.
    async fn version(&self, work: &mut Work) -> Result<i32, Error> {
        if let Some(version) = self.checked(work).await? {
            return Ok(version);
        }
        let others: bool = sqlx::query_scalar("select exists (select from app.secrets)")
            .fetch_one(work.connection())
            .await?;
        if others {
            // Whoever started at the same moment was first, or the row that proves the key is gone.
            return self.checked(work).await?.ok_or(Error::WrongKey);
        }
        let check = Secret::new(CHECK.to_owned());
        let id = Uuid::now_v7();
        self.add(work, (id, Kind::Check), 1, &check).await?;
        self.checked(work).await?.ok_or(Error::WrongKey)
    }

    /// The version of this master key, when it opens the row that proves it. Nothing when there is no such row.
    async fn checked(&self, work: &mut Work) -> Result<Option<i32>, Error> {
        let row = sqlx::query(
            "select id, ciphertext, data_key_wrapped, key_version from app.secrets
              where kind = 'check' for share",
        )
        .fetch_optional(work.connection())
        .await?;
        let Some(row) = row else { return Ok(None) };
        let id = row.try_get("id")?;
        match self.unseal(work, &row, (id, Kind::Check)).await {
            Ok(_) => Ok(Some(row.try_get("key_version")?)),
            Err(Error::Closed) => Err(Error::WrongKey),
            Err(other) => Err(other),
        }
    }

    async fn add(
        &self,
        work: &mut Work,
        (id, kind): (Uuid, Kind),
        version: i32,
        secret: &Secret,
    ) -> Result<(), Error> {
        let place = place_of_key(work, id, kind.stored());
        let mut data_key = no_key_yet();
        random(&mut data_key[..])?;
        let ciphertext = seal(
            &data_key,
            &place_of_value(&place, kind),
            secret.read().as_bytes(),
        )?;
        let wrapped = seal(&self.master, &place, &data_key[..])?;
        sqlx::query(
            "insert into app.secrets (id, kind, ciphertext, data_key_wrapped, key_version)
             values ($1, $2, $3, $4, $5)
             on conflict (workspace_id) where kind = 'check' do nothing",
        )
        .bind(id)
        .bind(kind.stored())
        .bind(ciphertext)
        .bind(wrapped)
        .bind(version)
        .execute(work.connection())
        .await?;
        Ok(())
    }

    async fn unseal(
        &self,
        work: &mut Work,
        row: &PgRow,
        (id, kind): (Uuid, Kind),
    ) -> Result<Secret, Error> {
        let place = place_of_key(work, id, kind.stored());
        let data_key = self.unwrap_key(row.try_get("data_key_wrapped")?, &place)?;
        let place = place_of_value(&place, kind);
        let mut value = open(&data_key, &place, row.try_get("ciphertext")?)?;
        // It moves on without a copy. What is no text is wiped as well.
        match String::from_utf8(std::mem::take(&mut *value)) {
            Ok(text) => Ok(Secret::new(text)),
            Err(error) => {
                error.into_bytes().zeroize();
                Err(Error::Closed)
            }
        }
    }

    fn unwrap_key(&self, wrapped: &[u8], place: &[u8]) -> Result<Key, Error> {
        let opened = open(&self.master, place, wrapped)?;
        let mut key = no_key_yet();
        if opened.len() != KEY {
            return Err(Error::Closed);
        }
        key.copy_from_slice(&opened);
        Ok(key)
    }
}

/// Where a data key belongs. It is part of what is sealed, so a key does not open in another row.
/// The workspace is the one that the program works in, and not what the database says it is.
fn place_of_key(work: &Work, id: Uuid, kind: &str) -> Vec<u8> {
    let workspace = Uuid::from(work.workspace());
    // Everything before the kind has a fixed length, so no two places look the same.
    [
        b"growthos 1 key ",
        &workspace.as_bytes()[..],
        id.as_bytes(),
        kind.as_bytes(),
    ]
    .concat()
}

/// Where a value belongs: with its data key, and to one owner. A key cannot stand in for a value.
fn place_of_value(place_of_key: &[u8], kind: Kind) -> Vec<u8> {
    [
        b"growthos 1 value ",
        &kind.whose().as_bytes()[..],
        place_of_key,
    ]
    .concat()
}

fn random(place: &mut [u8]) -> Result<(), Error> {
    SystemRandom::new()
        .fill(place)
        .map_err(|_| Error::NotEncrypted)
}

fn cipher(key: &[u8; KEY]) -> Result<LessSafeKey, Error> {
    let key = UnboundKey::new(&AES_256_GCM, key).map_err(|_| Error::NotEncrypted)?;
    Ok(LessSafeKey::new(key))
}

/// Encrypts: 12 random bytes, then what was encrypted, then its seal. A data key seals one value only, and the
/// master key far fewer than random numbers of this length allow.
fn seal(key: &[u8; KEY], place: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error> {
    let cipher = cipher(key)?;
    let mut nonce = [0; NONCE_LEN];
    random(&mut nonce)?;
    // As large as it will be from the start, so that nothing plain is left behind when it grows.
    let mut sealed = Vec::with_capacity(NONCE_LEN + plain.len() + AES_256_GCM.tag_len());
    sealed.extend_from_slice(&nonce);
    sealed.extend_from_slice(plain);
    let nonce = Nonce::assume_unique_for_key(nonce);
    let tag = cipher.seal_in_place_separate_tag(nonce, Aad::from(place), &mut sealed[NONCE_LEN..]);
    let Ok(tag) = tag else {
        sealed.zeroize();
        return Err(Error::NotEncrypted);
    };
    sealed.extend_from_slice(tag.as_ref());
    Ok(sealed)
}

fn open(key: &[u8; KEY], place: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let (nonce, sealed) = sealed.split_at_checked(NONCE_LEN).ok_or(Error::Closed)?;
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| Error::Closed)?;
    let mut value = Zeroizing::new(sealed.to_vec());
    let length = cipher(key)?
        .open_in_place(nonce, Aad::from(place), &mut value)
        .map_err(|_| Error::Closed)?
        .len();
    value.truncate(length);
    Ok(value)
}

fn digit(written: u8) -> Result<u8, BadFile> {
    match written {
        b'0'..=b'9' => Ok(written - b'0'),
        b'a'..=b'f' => Ok(written - b'a' + 10),
        _ => Err(BadFile::NoKey),
    }
}

/// Makes a master key and writes it into a new file, which only its owner may use.
///
/// # Errors
///
/// There is a file already, or it cannot be written. No file is ever replaced.
pub fn new_key_file(path: &Path) -> Result<(), BadFile> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut key = no_key_yet();
    SystemRandom::new()
        .fill(&mut key[..])
        .map_err(|_| BadFile::NoRandom)?;
    let mut text = Zeroizing::new([b'\n'; WRITTEN + 1]);
    text[..MARK.len()].copy_from_slice(MARK.as_bytes());
    for (pair, byte) in text[MARK.len()..WRITTEN]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(key.iter())
    {
        pair[0] = DIGITS[usize::from(byte >> 4)];
        pair[1] = DIGITS[usize::from(byte & 15)];
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let written = file.write_all(&text[..]).and_then(|()| file.sync_all());
    if let Err(problem) = written {
        // Half a key is of no use, and would be in the way of the next try.
        let _ = fs::remove_file(path);
        return Err(problem.into());
    }
    keep_name(path)
}

/// Makes sure that the name of a file is still there after a power cut.
fn keep_name(path: &Path) -> Result<(), BadFile> {
    File::open(folder_of(path))?.sync_all()?;
    Ok(())
}

/// Why no new master key took the place of the old one.
#[derive(Debug, thiserror::Error)]
pub enum NotChanged {
    #[error(transparent)]
    File(#[from] BadFile),
    /// Nothing was changed. The new file could not take this place later, which is worse.
    #[error(
        "nothing was changed, because the file of the master key cannot be replaced: {0}. The program has to be \
         able to write into its folder, and in a container the folder is mounted, not the file"
    )]
    Fixed(io::Error),
    #[error(
        "nothing was changed, because the file of the master key belongs to another user. Run this as that user"
    )]
    OfAnotherUser,
    #[error("the master key is being changed already")]
    Busy,
    #[error("nothing was changed, because the api was never started with this database")]
    Unused,
    /// Every secret needs the new key by now, and it is not yet in its place.
    #[error(
        "the database needs the key in {file} from now on. Keep that file, and run this again to put it in the \
         place of the old one: {1}",
        file = .0.display()
    )]
    Halfway(PathBuf, BadFile),
    /// The connection was lost at the moment of saving.
    #[error(
        "it is not known whether the database needs the key in {file} by now, or still the old one. Keep both \
         files, and run this again to finish it: {1}",
        file = .0.display()
    )]
    Unsure(PathBuf, Error),
    #[error(
        "the master key is changed, but the disk did not say that the new file will outlast a power cut. Keep a \
         copy of it now: {0}"
    )]
    MayBeLost(BadFile),
    #[error(
        "the database does not need the key in the file of the master key. It may need the one in {file}, which \
         cannot be read: {1}",
        file = .0.display()
    )]
    Unread(PathBuf, BadFile),
    #[error(
        "nothing was changed, because the secret {0} does not open. Its connection has to be removed first"
    )]
    Damaged(Uuid),
    #[error(transparent)]
    Vault(#[from] Error),
}

impl From<sqlx::Error> for NotChanged {
    fn from(error: sqlx::Error) -> Self {
        Self::Vault(error.into())
    }
}

/// A file beside that of the master key.
fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Where the new master key stands until every secret is wrapped with it.
fn next_to(path: &Path) -> PathBuf {
    beside(path, ".new")
}

fn folder_of(path: &Path) -> &Path {
    path.parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(problem) if problem.kind() != io::ErrorKind::NotFound => Err(problem),
        _ => Ok(()),
    }
}

/// Puts a new master key in place of the old one. The values stay as they are, and only their data keys are wrapped
/// again. When it was interrupted, the next call finishes it: at every moment the file, or the one beside it that
/// ends in `.new`, holds the key that fits. Programs that run meanwhile have to be started again.
///
/// It wraps the secrets of one workspace, and there is only one (D7). With a second one all have to be wrapped in
/// the same step.
///
/// # Errors
///
/// A file cannot be used, neither key fits, or the database refuses. [`NotChanged::Halfway`], [`NotChanged::Unsure`]
/// and [`NotChanged::MayBeLost`] mean that something was changed, and say what to keep.
pub async fn change_key(
    store: &Store,
    workspace: WorkspaceId,
    path: &Path,
) -> Result<(), NotChanged> {
    // Of a link, the file that it leads to.
    let path = &fs::canonicalize(path).map_err(BadFile::from)?;
    let folder = File::open(folder_of(path)).map_err(BadFile::from)?;
    match folder.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(NotChanged::Busy),
        Err(TryLockError::Error(problem)) => return Err(BadFile::from(problem).into()),
    }
    let old = Vault::from_file(path)?;
    let new_path = next_to(path);
    let mut work = store.begin(workspace).await.map_err(Error::from)?;
    // Nobody stores a secret meanwhile, because that looks at this row first. Without the row there is nothing to
    // hold on to, and nothing that says which key is the right one.
    let check = sqlx::query("select from app.secrets where kind = 'check' for update")
        .fetch_optional(work.connection())
        .await?;
    if check.is_none() {
        return Err(NotChanged::Unused);
    }
    match old.checked(&mut work).await {
        Ok(version) => {
            let version = version.ok_or(NotChanged::Unused)?;
            can_be_replaced(path)?;
            put_aside(&new_path)?;
            new_key_file(&new_path)?;
            let new = Vault::from_file(&new_path)?;
            if let Err(problem) = wrap_again(&mut work, &old, &new, version + 1).await {
                let _ = fs::remove_file(&new_path);
                return Err(problem);
            }
            if let Err(problem) = work.commit().await {
                return Err(NotChanged::Unsure(new_path, problem.into()));
            }
        }
        // An earlier call may have come as far as this.
        Err(Error::WrongKey) => match Vault::from_file(&new_path) {
            Ok(new) => {
                new.checked(&mut work).await?;
            }
            Err(BadFile::Io(problem)) if problem.kind() == io::ErrorKind::NotFound => {
                return Err(Error::WrongKey.into());
            }
            Err(problem) => return Err(NotChanged::Unread(new_path, problem)),
        },
        Err(other) => return Err(other.into()),
    }
    take_place(&new_path, path)
}

/// Makes room for a new key. This database does not need what an earlier call left there, because the old key fits.
/// It could be needed by another one, when the command ran with the wrong database, so a whole key is kept.
fn put_aside(new_path: &Path) -> Result<(), BadFile> {
    match Vault::from_file(new_path) {
        Err(BadFile::Io(problem)) if problem.kind() == io::ErrorKind::NotFound => {}
        Err(BadFile::NoKey) => fs::remove_file(new_path)?,
        _ => fs::rename(
            new_path,
            beside(new_path, &format!(".unused-{}", Uuid::now_v7())),
        )?,
    }
    Ok(())
}

/// Replaces the file with a copy of itself. A file that is mounted by itself or stands in a folder that cannot be
/// written to is found out like this before anything depends on it.
fn can_be_replaced(path: &Path) -> Result<(), NotChanged> {
    let copy = beside(path, ".try");
    let tried = (|| {
        remove_if_there(&copy)?;
        let mut text = Zeroizing::new(Vec::with_capacity(WRITTEN + 2));
        File::open(path)?.read_to_end(&mut text)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&copy)?;
        file.write_all(&text)?;
        file.sync_all()?;
        if file.metadata()?.uid() != fs::metadata(path)?.uid() {
            return Ok(false);
        }
        fs::rename(&copy, path)?;
        Ok(true)
    })();
    if !matches!(tried, Ok(true)) {
        let _ = fs::remove_file(&copy);
    }
    match tried {
        Ok(true) => Ok(()),
        Ok(false) => Err(NotChanged::OfAnotherUser),
        Err(problem) => Err(NotChanged::Fixed(problem)),
    }
}

fn take_place(new_path: &Path, path: &Path) -> Result<(), NotChanged> {
    fs::rename(new_path, path)
        .map_err(|why| NotChanged::Halfway(new_path.to_owned(), why.into()))?;
    keep_name(path).map_err(NotChanged::MayBeLost)
}

async fn wrap_again(
    work: &mut Work,
    old: &Vault,
    new: &Vault,
    version: i32,
) -> Result<(), NotChanged> {
    let rows = sqlx::query("select id, kind, data_key_wrapped from app.secrets order by id")
        .fetch_all(work.connection())
        .await?;
    for row in rows {
        let (id, kind): (Uuid, &str) = (row.try_get("id")?, row.try_get("kind")?);
        let place = place_of_key(work, id, kind);
        let key = old
            .unwrap_key(row.try_get("data_key_wrapped")?, &place)
            .map_err(|_| NotChanged::Damaged(id))?;
        sqlx::query("update app.secrets set data_key_wrapped = $2, key_version = $3 where id = $1")
            .bind(id)
            .bind(seal(&new.master, &place, &key[..])?)
            .bind(version)
            .execute(work.connection())
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::HashSet;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    use growthos_store::testing::{TestDatabase, holds_none_of};

    use super::*;

    /// Invented. No service knows it.
    const TYPED: &str = "Q7~vX!2m~Z9!kP~4t!Lw~8R";

    /// A folder of one test, which is gone after it.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("growthos-vault-{}", Uuid::now_v7()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn file(&self) -> PathBuf {
            self.0.join("master")
        }

        /// The keys that were put aside.
        fn unused(&self) -> Vec<Vec<u8>> {
            let files = fs::read_dir(&self.0).unwrap();
            files
                .map(|file| file.unwrap().path())
                .filter(|path| path.to_string_lossy().contains(".new.unused-"))
                .map(|path| fs::read(path).unwrap())
                .collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct Desk {
        folder: Folder,
        database: TestDatabase,
        workspace: WorkspaceId,
        vault: Vault,
        mistral: Of,
    }

    impl Desk {
        async fn new() -> Self {
            let folder = Folder::new();
            new_key_file(&folder.file()).unwrap();
            let database = TestDatabase::new().await;
            let workspace = database.store().create_workspace("One").await.unwrap();
            Self {
                vault: Vault::from_file(&folder.file()).unwrap(),
                folder,
                database,
                workspace,
                mistral: Of::Provider(Uuid::now_v7().into()),
            }
        }

        fn store(&self) -> &Store {
            self.database.store()
        }

        async fn work(&self) -> Work {
            self.store().begin(self.workspace).await.unwrap()
        }

        async fn stored(&self) -> SecretId {
            let mut work = self.work().await;
            let secret = Secret::new(TYPED.to_owned());
            let id = self.vault.store(&mut work, self.mistral, &secret).await;
            work.commit().await.unwrap();
            id.unwrap()
        }

        async fn opened(&self, vault: &Vault, id: SecretId, of: Of) -> Result<String, Error> {
            let mut work = self.work().await;
            let secret = vault.open(&mut work, id, of).await?.unwrap();
            Ok(secret.read().to_owned())
        }

        /// Changes something behind the back of the program, as somebody with the whole database can.
        async fn tamper(&self, change: &str) {
            use sqlx::Connection as _;
            let url = self.database.url();
            let mut owner = sqlx::PgConnection::connect(&url).await.unwrap();
            let workspace = Uuid::from(self.workspace);
            let set = format!("select set_config('app.workspace_id', '{workspace}', false)");
            for sql in [set, change.to_owned()] {
                sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
                    .execute(&mut owner)
                    .await
                    .unwrap();
            }
        }

        /// Every data key, and every number that was used once.
        async fn data_keys(&self, vault: &Vault) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
            let mut work = self.work().await;
            let rows: Vec<(Uuid, String, Vec<u8>, Vec<u8>)> = sqlx::query_as(
                "select id, kind, ciphertext, data_key_wrapped from app.secrets order by id",
            )
            .fetch_all(work.connection())
            .await
            .unwrap();
            let (mut keys, mut once) = (Vec::new(), Vec::new());
            for (id, kind, ciphertext, wrapped) in rows {
                let place = place_of_key(&work, id, &kind);
                keys.push(vault.unwrap_key(&wrapped, &place).unwrap().to_vec());
                once.extend([ciphertext, wrapped].map(|sealed| sealed[..NONCE_LEN].to_vec()));
            }
            (keys, once)
        }

        async fn key_again(&self) -> Vault {
            change_key(self.store(), self.workspace, &self.folder.file())
                .await
                .unwrap();
            Vault::from_file(&self.folder.file()).unwrap()
        }
    }

    #[tokio::test]
    async fn r19_vault_opens_what_it_stored_and_the_database_never_holds_it() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let again = desk.stored().await;
        assert_eq!(
            desk.opened(&desk.vault, id, desk.mistral).await.unwrap(),
            TYPED
        );
        let mut work = desk.work().await;
        let rows: Vec<(String, Vec<u8>, Vec<u8>)> =
            sqlx::query_as("select s::text, ciphertext, data_key_wrapped from app.secrets s")
                .fetch_all(work.connection())
                .await
                .unwrap();
        // With the row that proves the key.
        assert_eq!(rows.len(), 3);
        let typed = TYPED.as_bytes();
        for (text, ciphertext, wrapped) in &rows {
            assert!(!text.contains(TYPED));
            for part in typed.windows(6) {
                assert!(!ciphertext.windows(6).any(|one| one == part));
                assert!(!wrapped.windows(6).any(|one| one == part));
            }
        }
        assert_ne!(id, again);
    }

    /// The seal is worth nothing when a key or what is used once can be guessed, or comes twice.
    #[tokio::test]
    async fn r19_vault_has_another_random_key_for_each_value_and_uses_no_number_twice() {
        let desk = Desk::new().await;
        for _ in 0..3 {
            desk.stored().await;
        }
        let (keys, once) = desk.data_keys(&desk.vault).await;
        // With the row that proves the key.
        assert_eq!(keys.len(), 4);
        for key in &keys {
            // Of 32 random bytes hardly any two are the same.
            assert!(key.iter().collect::<HashSet<_>>().len() > 16);
        }
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), 4);
        assert_eq!(once.iter().collect::<HashSet<_>>().len(), 8);

        // Another master key wraps the same ones, with new numbers.
        let new = desk.key_again().await;
        let (same, later) = desk.data_keys(&new).await;
        assert!(same == keys);
        // The values stay as they are, each with its number.
        assert_eq!(once.iter().chain(&later).collect::<HashSet<_>>().len(), 12);
    }

    static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    struct Log;

    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Write::write(&mut *LOG.lock().unwrap(), bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The keys that never leave this file. What the owner typed is followed through the whole api in its tests.
    #[tokio::test]
    async fn r19_vault_tells_no_log_a_data_key_or_a_master_key() {
        tracing_subscriber::fmt()
            .with_max_level(tracing_subscriber::filter::LevelFilter::TRACE)
            .with_writer(|| Log)
            .init();
        let desk = Desk::new().await;
        // As the program does it, because the store of the tests says nothing of what it asks the database.
        let store = &Store::connect(&desk.database.url()).await.unwrap();
        let mut work = store.begin(desk.workspace).await.unwrap();
        let secret = Secret::new(TYPED.to_owned());
        let id = desk.vault.store(&mut work, desk.mistral, &secret).await;
        let id = id.unwrap();
        work.commit().await.unwrap();
        change_key(store, desk.workspace, &desk.folder.file())
            .await
            .unwrap();
        let new = Vault::from_file(&desk.folder.file()).unwrap();
        let mut work = store.begin(desk.workspace).await.unwrap();
        let opened = new.open(&mut work, id, desk.mistral).await.unwrap();
        assert!(opened.unwrap().read() == TYPED);

        let (mut keys, _) = desk.data_keys(&new).await;
        keys.extend([desk.vault.master.to_vec(), new.master.to_vec()]);
        keys.push(TYPED.as_bytes().to_vec());
        let log = LOG.lock().unwrap().clone();
        for heard in ["insert into app.secrets", "select ciphertext, data_key"] {
            assert!(String::from_utf8_lossy(&log).contains(heard), "{heard}");
        }
        for key in &keys {
            holds_none_of(key, &log, "the log");
        }
    }

    #[tokio::test]
    async fn r19_vault_opens_nothing_in_another_place() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        // Of another provider.
        let deep_seek = Of::Provider(Uuid::now_v7().into());
        let of_another = desk.opened(&desk.vault, id, deep_seek).await;
        assert!(matches!(of_another, Err(Error::Closed)));
        // In another row, whole or in part.
        for columns in [
            "ciphertext, data_key_wrapped",
            "ciphertext",
            "data_key_wrapped",
        ] {
            let desk = Desk::new().await;
            let (id, other) = (desk.stored().await, desk.stored().await);
            let (first, second) = (Uuid::from(id), Uuid::from(other));
            desk.tamper(&format!(
                "update app.secrets set ({columns}) = (select {columns} from app.secrets where id = '{second}')
                  where id = '{first}'"
            ))
            .await;
            let moved = desk.opened(&desk.vault, id, desk.mistral).await;
            assert!(matches!(moved, Err(Error::Closed)), "{columns}");
            assert!(desk.opened(&desk.vault, other, desk.mistral).await.is_ok());
        }
        // Of another kind: the row that proves the key is no key of a provider.
        let mut work = desk.work().await;
        let check: Uuid = sqlx::query_scalar("select id from app.secrets where kind = 'check'")
            .fetch_one(work.connection())
            .await
            .unwrap();
        let as_key = desk.opened(&desk.vault, check.into(), desk.mistral).await;
        assert!(matches!(as_key, Err(Error::Closed)));
        drop(work);
        // In another workspace there is nothing with this id, and a copy of the row does not open.
        let two = desk.store().create_workspace("Two").await.unwrap();
        let mut there = desk.store().begin(two).await.unwrap();
        let none = desk.vault.open(&mut there, id, desk.mistral).await.unwrap();
        assert!(none.is_none());
        drop(there);
        desk.tamper(&format!(
            "update app.secrets set workspace_id = '{}' where id = '{}'",
            Uuid::from(two),
            Uuid::from(id)
        ))
        .await;
        let mut there = desk.store().begin(two).await.unwrap();
        let moved = desk.vault.open(&mut there, id, desk.mistral).await;
        assert!(matches!(moved, Err(Error::Closed)));
        drop(there);
        // Not even when the database says that it is the first one.
        desk.tamper(&format!(
            "alter table app.secrets disable row level security;
             create or replace function app.current_workspace() returns uuid language sql stable
               as $$ select '{}'::uuid $$",
            Uuid::from(desk.workspace)
        ))
        .await;
        let mut there = desk.store().begin(two).await.unwrap();
        let moved = desk.vault.open(&mut there, id, desk.mistral).await;
        assert!(matches!(moved, Err(Error::Closed)));
    }

    #[tokio::test]
    async fn r19_vault_opens_nothing_that_was_changed() {
        let desk = Desk::new().await;
        for column in ["ciphertext", "data_key_wrapped"] {
            // What was used once, what was encrypted, and its seal.
            for place in ["0", "15", "octet_length(is) - 1"] {
                let id = desk.stored().await;
                let place = place.replace("is", column);
                desk.tamper(&format!(
                    "update app.secrets set {column} = set_byte({column}, {place}, get_byte({column}, {place}) # 1)
                      where id = '{}'",
                    Uuid::from(id)
                ))
                .await;
                let changed = desk.opened(&desk.vault, id, desk.mistral).await;
                assert!(matches!(changed, Err(Error::Closed)), "{column} {place}");
            }
        }
    }

    #[tokio::test]
    async fn r19_vault_with_another_master_key_stops_and_changes_nothing() {
        let desk = Desk::new().await;
        desk.vault
            .check(desk.store(), desk.workspace)
            .await
            .unwrap();
        // Also before anything was stored.
        let elsewhere = Folder::new();
        new_key_file(&elsewhere.file()).unwrap();
        let other = Vault::from_file(&elsewhere.file()).unwrap();
        let checked = other.check(desk.store(), desk.workspace).await;
        assert!(matches!(checked, Err(Error::WrongKey)));
        let mut work = desk.work().await;
        let secret = Secret::new(TYPED.to_owned());
        let stored = other.store(&mut work, desk.mistral, &secret).await;
        assert!(matches!(stored, Err(Error::WrongKey)));
        drop(work);
        desk.vault
            .check(desk.store(), desk.workspace)
            .await
            .unwrap();

        // Without the row that proves the key nobody can say which one is right.
        let id = desk.stored().await;
        desk.tamper("delete from app.secrets where kind = 'check'")
            .await;
        let checked = desk.vault.check(desk.store(), desk.workspace).await;
        assert!(matches!(checked, Err(Error::WrongKey)));
        assert_eq!(
            desk.opened(&desk.vault, id, desk.mistral).await.unwrap(),
            TYPED
        );
    }

    /// The worker can be the first one to see a new database.
    #[tokio::test]
    async fn r19_vault_has_nothing_to_check_before_there_is_a_workspace() {
        let desk = Desk::new().await;
        let nobody = Uuid::now_v7().into();
        desk.vault.check(desk.store(), nobody).await.unwrap();
        let mut work = desk.work().await;
        let rows: i64 = sqlx::query_scalar("select count(*) from app.secrets")
            .fetch_one(work.connection())
            .await
            .unwrap();
        assert_eq!(rows, 0);
    }

    /// The api and the worker start at the same moment.
    #[tokio::test]
    async fn r19_vault_is_checked_by_two_programs_at_once() {
        let desk = Desk::new().await;
        let check = || desk.vault.check(desk.store(), desk.workspace);
        let (one, two, three) = tokio::join!(check(), check(), check());
        assert!(one.is_ok() && two.is_ok() && three.is_ok());
    }

    #[tokio::test]
    async fn r19_vault_gets_a_new_master_key_in_place_of_the_old_one() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let before = fs::read(desk.folder.file()).unwrap();
        let new = desk.key_again().await;
        assert_ne!(before, fs::read(desk.folder.file()).unwrap());
        assert!(!next_to(&desk.folder.file()).exists());
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
        // The old one opens nothing, and a program that still has it stores nothing.
        let old = desk.opened(&desk.vault, id, desk.mistral).await;
        assert!(matches!(old, Err(Error::Closed)));
        let mut work = desk.work().await;
        let secret = Secret::new(TYPED.to_owned());
        let stored = desk.vault.store(&mut work, desk.mistral, &secret).await;
        assert!(matches!(stored, Err(Error::WrongKey)));
        drop(work);
        let mut work = desk.work().await;
        let versions: Vec<i32> = sqlx::query_scalar("select key_version from app.secrets")
            .fetch_all(work.connection())
            .await
            .unwrap();
        assert_eq!(versions, [2, 2]);
    }

    /// The power goes away at any moment, and the next call finishes it.
    #[tokio::test]
    async fn r19_vault_finishes_a_change_of_the_master_key_that_was_interrupted() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let file = desk.folder.file();
        // Before a secret was wrapped with the new key, which may be half written.
        for left in [&b"growthos-master-key:12"[..], b""] {
            fs::write(next_to(&file), left).unwrap();
            fs::write(beside(&file, ".try"), left).unwrap();
            let new = desk.key_again().await;
            assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
        }

        // After they were wrapped, and before the new key took the place of the old one.
        let old = fs::read(&file).unwrap();
        desk.key_again().await;
        fs::rename(&file, next_to(&file)).unwrap();
        fs::write(&file, old).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let needed = fs::read(next_to(&file)).unwrap();
        let new = desk.key_again().await;
        assert_eq!(fs::read(&file).unwrap(), needed);
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);

        // The one that is needed cannot be read, and that is said.
        fs::rename(&file, next_to(&file)).unwrap();
        new_key_file(&file).unwrap();
        fs::set_permissions(next_to(&file), fs::Permissions::from_mode(0o644)).unwrap();
        let unread = change_key(desk.store(), desk.workspace, &file).await;
        assert!(matches!(
            unread,
            Err(NotChanged::Unread(_, BadFile::OpenToOthers))
        ));
        fs::set_permissions(next_to(&file), fs::Permissions::from_mode(0o600)).unwrap();
        desk.key_again().await;

        // A key of another database changes nothing.
        let elsewhere = Folder::new();
        new_key_file(&elsewhere.file()).unwrap();
        let refused = change_key(desk.store(), desk.workspace, &elsewhere.file()).await;
        assert!(matches!(refused, Err(NotChanged::Vault(Error::WrongKey))));
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
    }

    /// The connection is lost while the database saves, and nobody knows whether it did.
    #[tokio::test]
    async fn r19_vault_keeps_both_master_keys_until_the_database_has_saved() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let file = desk.folder.file();
        let before = fs::read(&file).unwrap();
        desk.tamper(
            "create function app.no() returns trigger language plpgsql as $$ begin raise 'no'; end $$;
             create constraint trigger no after update on app.secrets deferrable initially deferred
               for each row execute function app.no()",
        )
        .await;
        let unsure = change_key(desk.store(), desk.workspace, &file).await;
        assert!(matches!(unsure, Err(NotChanged::Unsure(_, _))));
        assert!(fs::read(&file).unwrap() == before);
        // The copy that was put there to try it is for its owner only.
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        let left = fs::read(next_to(&file)).unwrap();
        desk.tamper("drop trigger no on app.secrets").await;
        let new = desk.key_again().await;
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
        // A whole key is never thrown away, because another database may need it.
        assert!(desk.folder.unused().contains(&left));
    }

    #[tokio::test]
    async fn r19_vault_changes_no_master_key_while_a_secret_does_not_open() {
        let desk = Desk::new().await;
        let (id, damaged) = (desk.stored().await, desk.stored().await);
        desk.tamper(&format!(
            "update app.secrets set data_key_wrapped = set_byte(data_key_wrapped, 20, 0) where id = '{0}';
             update app.secrets set data_key_wrapped = set_byte(data_key_wrapped, 21, 0) where id = '{0}'",
            Uuid::from(damaged)
        ))
        .await;
        let file = desk.folder.file();
        let refused = change_key(desk.store(), desk.workspace, &file).await;
        assert!(matches!(refused, Err(NotChanged::Damaged(which)) if which == Uuid::from(damaged)));
        assert!(!next_to(&file).exists());
        let same = Vault::from_file(&file).unwrap();
        assert_eq!(desk.opened(&same, id, desk.mistral).await.unwrap(), TYPED);
    }

    /// What was stored in the last moment is wrapped with the new key as well.
    #[tokio::test]
    async fn r19_vault_loses_nothing_that_is_stored_while_the_master_key_changes() {
        let desk = Desk::new().await;
        desk.stored().await;
        let mut work = desk.work().await;
        let secret = Secret::new(TYPED.to_owned());
        let id = desk.vault.store(&mut work, desk.mistral, &secret).await;
        let id = id.unwrap();
        let (_, new) = tokio::join!(
            async {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                work.commit().await.unwrap();
            },
            desk.key_again()
        );
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
    }

    /// Nothing is changed when the new file could not take its place afterwards.
    #[tokio::test]
    async fn r19_vault_keeps_the_old_master_key_when_its_file_cannot_be_replaced() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let file = desk.folder.file();
        let change = || change_key(desk.store(), desk.workspace, &file);
        // Something is in the way that cannot be removed like a file.
        fs::create_dir(beside(&file, ".try")).unwrap();
        assert!(matches!(change().await, Err(NotChanged::Fixed(_))));
        fs::remove_dir(beside(&file, ".try")).unwrap();
        // It belongs to somebody else. Only the first user of a machine can try this.
        if std::os::unix::fs::chown(&file, Some(1), None).is_ok() {
            assert!(matches!(change().await, Err(NotChanged::OfAnotherUser)));
            assert!(!beside(&file, ".try").exists());
            std::os::unix::fs::chown(&file, Some(0), None).unwrap();
        }
        // Somebody else changes it at the moment.
        let folder = File::open(&desk.folder.0).unwrap();
        folder.lock().unwrap();
        assert!(matches!(change().await, Err(NotChanged::Busy)));
        folder.unlock().unwrap();
        assert!(!next_to(&file).exists());
        let same = Vault::from_file(&file).unwrap();
        assert_eq!(desk.opened(&same, id, desk.mistral).await.unwrap(), TYPED);

        // Should it fail all the same, it says which file is needed from now on.
        let Err(halfway) = take_place(&next_to(&file), &desk.folder.0) else {
            panic!("a file took the place of a folder")
        };
        assert!(halfway.to_string().contains("master.new from now on"));
    }

    #[tokio::test]
    async fn r19_vault_changes_the_master_key_that_a_link_leads_to() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let link = desk.folder.0.join("link");
        std::os::unix::fs::symlink(desk.folder.file(), &link).unwrap();
        change_key(desk.store(), desk.workspace, &link)
            .await
            .unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        let new = Vault::from_file(&desk.folder.file()).unwrap();
        assert_eq!(desk.opened(&new, id, desk.mistral).await.unwrap(), TYPED);
    }

    #[tokio::test]
    async fn r19_vault_has_no_master_key_to_change_before_the_first_start() {
        let desk = Desk::new().await;
        let file = desk.folder.file();
        // Left by a change for another database, which needs it.
        new_key_file(&next_to(&file)).unwrap();
        let needed = fs::read(next_to(&file)).unwrap();
        for workspace in [desk.workspace, Uuid::now_v7().into()] {
            let refused = change_key(desk.store(), workspace, &file).await;
            assert!(matches!(refused, Err(NotChanged::Unused)));
            assert!(fs::read(next_to(&file)).unwrap() == needed);
        }
    }

    #[tokio::test]
    async fn r19_vault_writes_no_new_master_key_beside_a_file_that_is_none() {
        let desk = Desk::new().await;
        let nothing = desk.folder.0.join("nothing");
        let refused = change_key(desk.store(), desk.workspace, &nothing).await;
        assert!(matches!(refused, Err(NotChanged::File(_))));
        assert!(!next_to(&nothing).exists());
    }

    #[test]
    fn r19_a_pasted_key_loses_only_what_came_along_with_it() {
        let pasted =
            |typed: &str| Secret::pasted(typed.to_owned()).map(|one| one.read().to_owned());
        for typed in ["a key", " a key", "a key\n", "\t a key \r\n"] {
            assert_eq!(pasted(typed).as_deref(), Some("a key"), "{typed:?}");
        }
        assert_eq!(
            pasted(&"x".repeat(LONGEST)).map(|key| key.len()),
            Some(LONGEST)
        );
        for typed in [String::new(), " \n".to_owned(), "x".repeat(LONGEST + 1)] {
            assert_eq!(pasted(&typed), None);
        }
    }

    #[test]
    fn r19_vault_takes_only_a_master_key_that_nobody_else_can_read() {
        let folder = Folder::new();
        let file = folder.file();
        assert!(matches!(Vault::from_file(&file), Err(BadFile::Io(_))));
        new_key_file(&file).unwrap();
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        // It is never written over.
        let written = fs::read_to_string(&file).unwrap();
        assert!(matches!(new_key_file(&file), Err(BadFile::Io(_))));
        assert_eq!(fs::read_to_string(&file).unwrap(), written);
        for mode in [0o640, 0o604, 0o620, 0o660] {
            fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
            assert!(matches!(
                Vault::from_file(&file),
                Err(BadFile::OpenToOthers)
            ));
        }
        fs::set_permissions(&file, fs::Permissions::from_mode(0o400)).unwrap();
        assert!(Vault::from_file(&file).is_ok());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let written = written.trim_end();
        for wrong in [
            String::new(),
            written[MARK.len()..].to_owned(),
            written[..written.len() - 1].to_owned(),
            format!("{written}0"),
            format!("{written}\n{written}"),
            format!("{}g", &written[..written.len() - 1]),
            written.replace(MARK, "growthos-master-kez:"),
        ] {
            fs::write(&file, &wrong).unwrap();
            let Err(problem) = Vault::from_file(&file) else {
                panic!("it was taken for a key")
            };
            assert_eq!(problem.to_string(), "the file holds no master key");
        }
        assert!(matches!(Vault::from_file(&folder.0), Err(BadFile::NoKey)));
        // Reading from a pipe would wait for ever.
        let pipe = folder.0.join("pipe");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        assert!(matches!(Vault::from_file(&pipe), Err(BadFile::NoKey)));
    }

    #[tokio::test]
    async fn r19_vault_forgets_a_secret_for_good() {
        let desk = Desk::new().await;
        let id = desk.stored().await;
        let mut work = desk.work().await;
        assert!(Vault::forget(&mut work, id).await.unwrap());
        assert!(!Vault::forget(&mut work, id).await.unwrap());
        assert!(
            desk.vault
                .open(&mut work, id, desk.mistral)
                .await
                .unwrap()
                .is_none()
        );
        // What proves the key stays.
        let check: Uuid = sqlx::query_scalar("select id from app.secrets")
            .fetch_one(work.connection())
            .await
            .unwrap();
        assert!(!Vault::forget(&mut work, check.into()).await.unwrap());
        // A value is never changed in place, also not by mistake.
        let changed = sqlx::query("update app.secrets set ciphertext = data_key_wrapped")
            .execute(work.connection())
            .await;
        assert!(changed.is_err());
    }
}
