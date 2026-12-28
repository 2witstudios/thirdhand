// A Swing window with a password field and a text field. What has the cursor is said as it starts: password, text or nothing.
import java.nio.file.Files;
import java.nio.file.Path;
import javax.swing.*;

public class Swing {
    public static void main(String[] args) {
        SwingUtilities.invokeLater(() -> {
            JFrame window = new JFrame("Swing");
            JPanel page = new JPanel();
            page.setFocusable(true);
            JPasswordField password = new JPasswordField(20);
            JTextField text = new JTextField("Words", 20);
            page.add(password);
            page.add(text);
            window.add(page);
            window.setBounds(420, 300, 300, 160);
            window.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
            window.setVisible(true);
            JComponent has = args[0].equals("password") ? password : args[0].equals("text") ? text : page;
            has.requestFocusInWindow();
            try {
                Files.writeString(Path.of(args[1]), "" + ProcessHandle.current().pid());
            } catch (java.io.IOException e) {
                throw new RuntimeException(e);
            }
        });
    }
}
