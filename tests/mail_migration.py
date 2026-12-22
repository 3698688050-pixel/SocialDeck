"""Execute the checked-in migration against disposable SQLite databases only."""
from pathlib import Path
import sqlite3
import tempfile
import unittest

SQL = (Path(__file__).resolve().parents[1] / 'src-tauri/migrations/mail/001.sql').read_text(encoding='utf-8')
SQL_002 = (Path(__file__).resolve().parents[1] / 'src-tauri/migrations/mail/002.sql').read_text(encoding='utf-8')
SQL_003 = (Path(__file__).resolve().parents[1] / 'src-tauri/migrations/mail/003.sql').read_text(encoding='utf-8')
SQL_004 = (Path(__file__).resolve().parents[1] / 'src-tauri/migrations/mail/004.sql').read_text(encoding='utf-8')
APP = 0x53444D31


def migrate(db, sql=SQL):
    try:
        db.executescript(sql)
    except sqlite3.Error:
        db.rollback()
        raise


class Migration(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(':memory:')
        self.addCleanup(self.db.close)

    def test_rollback(self):
        with self.assertRaises(sqlite3.Error):
            migrate(self.db, SQL.replace('COMMIT;', 'INSERT INTO nonexistent VALUES(1);'))
        for pragma in ['user_version', 'application_id']:
            self.assertEqual(self.db.execute('PRAGMA ' + pragma).fetchone(), (0,))
        self.assertEqual(self.db.execute('SELECT count(*) FROM sqlite_master').fetchone(), (0,))
        migrate(self.db)

    def test_existing_and_newer_are_untouched(self):
        self.db.execute('CREATE TABLE marker (n INTEGER)')
        self.db.execute('INSERT INTO marker VALUES (7)')
        with self.assertRaises(sqlite3.Error):
            migrate(self.db)
        self.assertEqual(self.db.execute('SELECT n FROM marker').fetchone(), (7,))
        self.db.execute('PRAGMA user_version = 2')
        with self.assertRaises(sqlite3.Error):
            migrate(self.db)
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (2,))

    def test_reopen_and_columns(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'index.sqlite3'
            db = sqlite3.connect(path)
            try:
                migrate(db)
            finally:
                db.close()
            db = sqlite3.connect(path)
            try:
                self.assertEqual(db.execute('PRAGMA application_id').fetchone(), (APP,))
                self.assertEqual(db.execute('PRAGMA user_version').fetchone(), (1,))
                with self.assertRaises(sqlite3.Error):
                    migrate(db)
                tables = db.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()
                self.assertEqual(len(tables), 4)
                for (table,) in tables:
                    for (name,) in db.execute('SELECT name FROM pragma_table_info(?)', (table,)):
                        self.assertNotRegex(name, 'password|token|body|secret|content|recipient')
                self.assertEqual(db.execute('PRAGMA quick_check').fetchone(), ('ok',))
            finally:
                db.close()

    def test_scope_epoch_dedup_and_local_cascade(self):
        migrate(self.db)
        run = self.db.execute
        run("""INSERT INTO mail_accounts(workspace_id,account_id,display_name,address,mode,
            imap_host,imap_port,imap_tls,imap_auth,created_at_ms)
            VALUES('default','a','','','standard','mock.invalid',993,'implicit','oauth',1)""")
        cursor = "INSERT INTO mail_sync_state VALUES(?, 'a','INBOX',7,NULL)"
        with self.assertRaises(sqlite3.IntegrityError):
            run(cursor, ('other',))
        run(cursor, ('default',))
        msg = "INSERT INTO mail_messages VALUES('default','a','INBOX',?,?,NULL,NULL,1,0,'pending')"
        run(msg, (7, 11))
        for bad in [(7, 11), (7, 0), (8, 11)]:
            with self.assertRaises(sqlite3.IntegrityError):
                run(msg, bad)
        event = "INSERT INTO notification_events VALUES(?,?,?,?,'r','newMail','',NULL,1,1,'pending','key')"
        run(event, ('default', 'e', 'mail', 'a'))
        for bad in [('default', 'e2', 'mail', 'a'), ('other', 'e', 'mail', 'a')]:
            with self.assertRaises(sqlite3.IntegrityError):
                run(event, bad)
        run(event, ('other', 'e', 'application', None))
        run("DELETE FROM mail_accounts WHERE workspace_id='default' AND account_id='a'")
        self.assertEqual(run('SELECT workspace_id FROM notification_events').fetchall(), [('other',)])
        self.assertEqual(run('SELECT count(*) FROM mail_messages').fetchone(), (0,))
        self.assertFalse(run('PRAGMA foreign_key_check').fetchall())

    def test_v1_to_v2_to_v4_upgrade_and_rollback(self):
        migrate(self.db, SQL)
        migrate(self.db, SQL_002)
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (2,))
        with self.assertRaises(sqlite3.Error):
            migrate(self.db, SQL_003.replace('COMMIT;', 'INSERT INTO nonexistent VALUES(1);'))
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (2,))
        migrate(self.db, SQL_003)
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (3,))
        tables = [r[0] for r in self.db.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()]
        self.assertEqual(len(tables), 7)
        for table in tables:
            for (name,) in self.db.execute('SELECT name FROM pragma_table_info(?)', (table,)):
                self.assertNotRegex(name, 'password|token|body|secret|content|recipient')
        self.assertEqual(self.db.execute('PRAGMA quick_check').fetchone(), ('ok',))
        with self.assertRaises(sqlite3.Error):
            migrate(self.db, SQL_004.replace('COMMIT;', 'INSERT INTO nonexistent VALUES(1);'))
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (3,))
        migrate(self.db, SQL_004)
        self.assertEqual(self.db.execute('PRAGMA user_version').fetchone(), (4,))
        columns = [r[1] for r in self.db.execute('PRAGMA table_info(mail_accounts)').fetchall()]
        for name in ['imap_auth_mode', 'smtp_auth_mode', 'provider_preset', 'bridge_mode', 'bridge_cert_sha256']:
            self.assertIn(name, columns)
        self.assertEqual(self.db.execute('PRAGMA quick_check').fetchone(), ('ok',))


if __name__ == '__main__':
    unittest.main()
