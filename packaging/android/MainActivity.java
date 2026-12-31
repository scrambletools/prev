package run.prev;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.res.Configuration;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.system.ErrnoException;
import android.system.Os;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.webkit.MimeTypeMap;
import android.widget.Toast;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("prev_mobile");
    }

    private static final int PICKED = 1;

    private final ExecutorService copying = Executors.newSingleThreadExecutor();
    private File copies;
    private int count;
    private Keyboard keyboard;

    private native void opened(String path);

    private native void typed(String text);

    private native void sized(int width, int height);

    private native void themed(boolean dark);

    private native void inset(int top, int right, int bottom, int left);

    @Override
    protected void onCreate(Bundle state) {
        copies = new File(getCacheDir(), "opened");
        try {
            Os.setenv("TMPDIR", getCacheDir().getPath(), true);
            Os.setenv("HOME", getFilesDir().getPath(), true);
        } catch (ErrnoException error) {
            throw new IllegalStateException(error);
        }
        copying.execute(() -> delete(copies));
        super.onCreate(state);
        keyboard = new Keyboard(this);
        addContentView(keyboard, new ViewGroup.LayoutParams(1, 1));
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            inset(insets);
            return view.onApplyWindowInsets(insets);
        });
        if (state == null) {
            take(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        take(intent);
    }

    @Override
    protected void onDestroy() {
        // The native side runs once for each process, and has nothing to save.
        Process.killProcess(Process.myPid());
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        sized(width, height);
        super.surfaceChanged(holder, format, width, height);
    }

    @SuppressWarnings("deprecation")
    @Override
    public void onConfigurationChanged(Configuration changed) {
        boolean dark = (changed.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        themed(dark);
        super.onConfigurationChanged(changed);
        View decor = getWindow().getDecorView();
        int dim = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        int shown = decor.getSystemUiVisibility();
        decor.setSystemUiVisibility(dark ? shown & ~dim : shown | dim);
        if (Build.VERSION.SDK_INT >= 30) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                    | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            getWindow().getInsetsController().setSystemBarsAppearance(dark ? 0 : light, light);
        }
    }

    @SuppressWarnings("deprecation")
    private void inset(WindowInsets insets) {
        if (Build.VERSION.SDK_INT >= 30) {
            Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            inset(bars.top, bars.right, bars.bottom, bars.left);
        } else {
            inset(insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetRight(),
                    insets.getStableInsetBottom(), insets.getSystemWindowInsetLeft());
        }
    }

    @SuppressWarnings("deprecation")
    private void take(Intent intent) {
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            copy(intent.getData());
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            copy(intent.getParcelableExtra(Intent.EXTRA_STREAM));
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICKED && result == RESULT_OK && data != null) {
            copy(data.getData());
        }
    }

    private void copy(Uri uri) {
        if (uri == null) {
            return;
        }
        File folder = new File(copies, Integer.toString(count++));
        copying.execute(() -> {
            try {
                String path = copy(uri, folder).getPath();
                runOnUiThread(() -> opened(path));
            } catch (IOException | RuntimeException error) {
                String reason = error.getLocalizedMessage();
                runOnUiThread(() -> Toast.makeText(this, reason, Toast.LENGTH_LONG).show());
            }
        });
    }

    private File copy(Uri uri, File folder) throws IOException {
        if (!folder.isDirectory() && !folder.mkdirs()) {
            throw new IOException(folder.getPath());
        }
        String type = getContentResolver().getType(uri);
        String name = name(uri, type);
        if (type != null && (type.startsWith("image/hei") || type.equals("image/avif"))) {
            return decoded(uri, new File(folder, name.replaceFirst("\\.[^.]*$", "") + ".png"));
        }
        File file = new File(folder, name);
        try (InputStream from = getContentResolver().openInputStream(uri);
                OutputStream to = new FileOutputStream(file)) {
            if (from == null) {
                throw new IOException(name);
            }
            byte[] part = new byte[1 << 16];
            for (int length; (length = from.read(part)) > 0; ) {
                to.write(part, 0, length);
            }
        }
        return file;
    }

    /** Android has the HEIC and AVIF decoders that prev itself does not carry. */
    private File decoded(Uri uri, File file) throws IOException {
        ImageDecoder.Source source = ImageDecoder.createSource(getContentResolver(), uri);
        Bitmap image = ImageDecoder.decodeBitmap(source,
                (decoder, info, from) -> decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE));
        try (OutputStream to = new FileOutputStream(file)) {
            image.compress(Bitmap.CompressFormat.PNG, 100, to);
        }
        return file;
    }

    private String name(Uri uri, String type) {
        String name = null;
        try (Cursor found = getContentResolver().query(uri,
                new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (found != null && found.moveToFirst()) {
                name = found.getString(0);
            }
        } catch (RuntimeException error) {
            name = null;
        }
        if (name == null) {
            name = uri.getLastPathSegment();
        }
        name = name == null ? "" : name.replaceAll("[/\\\\\\x00]", "_");
        if (name.isEmpty() || name.equals(".") || name.equals("..")) {
            name = "file";
        }
        String extension = MimeTypeMap.getSingleton().getExtensionFromMimeType(type);
        return name.contains(".") || extension == null ? name : name + "." + extension;
    }

    private static void delete(File file) {
        File[] inside = file.listFiles();
        if (inside != null) {
            for (File each : inside) {
                delete(each);
            }
        }
        file.delete();
    }

    private void show(Intent intent, int request) {
        runOnUiThread(() -> {
            try {
                startActivityForResult(intent, request);
            } catch (RuntimeException error) {
                Toast.makeText(this, error.getLocalizedMessage(), Toast.LENGTH_LONG).show();
            }
        });
    }

    void pick(String types) {
        show(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .putExtra(Intent.EXTRA_MIME_TYPES, types.split(" ")), PICKED);
    }

    void pickPhoto() {
        show(Build.VERSION.SDK_INT >= 33
                ? new Intent(MediaStore.ACTION_PICK_IMAGES).setType("image/*")
                : new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("image/*"), PICKED);
    }

    void openUrl(String url) {
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.ROOT);
        if (scheme.equals("http") || scheme.equals("https") || scheme.equals("mailto") || scheme.equals("tel")) {
            show(new Intent(scheme.equals("mailto") ? Intent.ACTION_SENDTO
                    : scheme.equals("tel") ? Intent.ACTION_DIAL : Intent.ACTION_VIEW, uri), -1);
        }
    }

    void copyText(String text) {
        runOnUiThread(() -> ((ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE))
                .setPrimaryClip(ClipData.newPlainText("prev", text)));
    }

    void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    void keyboard(boolean show) {
        runOnUiThread(() -> {
            InputMethodManager input = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (show) {
                keyboard.requestFocus();
                input.restartInput(keyboard);
                input.showSoftInput(keyboard, 0);
            } else {
                input.hideSoftInputFromWindow(keyboard.getWindowToken(), 0);
            }
        });
    }

    /** Takes what the keyboard types; the fields are drawn by prev, not Android. */
    private final class Keyboard extends View {
        Keyboard(Context context) {
            super(context);
            setFocusableInTouchMode(true);
            setDefaultFocusHighlightEnabled(false);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            info.inputType = EditorInfo.TYPE_CLASS_TEXT
                    | EditorInfo.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                    | EditorInfo.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
            info.imeOptions = EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_FULLSCREEN;
            return new Typing(this);
        }
    }

    private final class Typing extends BaseInputConnection {
        private String composing = "";

        Typing(View view) {
            super(view, false);
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            composing = text.toString();
            return true;
        }

        @Override
        public boolean finishComposingText() {
            String text = composing;
            composing = "";
            if (!text.isEmpty()) {
                typed(text);
            }
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            composing = "";
            if (text.toString().equals("\n")) {
                return performEditorAction(EditorInfo.IME_ACTION_SEARCH);
            }
            typed(text.toString());
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            for (int i = 0; i < before; i++) {
                press(android.view.KeyEvent.KEYCODE_DEL);
            }
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            press(android.view.KeyEvent.KEYCODE_ENTER);
            return true;
        }

        private void press(int key) {
            sendKeyEvent(new android.view.KeyEvent(android.view.KeyEvent.ACTION_DOWN, key));
            sendKeyEvent(new android.view.KeyEvent(android.view.KeyEvent.ACTION_UP, key));
        }
    }
}
