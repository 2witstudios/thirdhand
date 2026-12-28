import javax.swing.*;
public class Swing { public static void main(String[] x) { SwingUtilities.invokeLater(() -> {
  JFrame f = new JFrame("Probe Swing"); f.setLayout(null); f.setBounds(20, 20, 376, 240);
  JTextField a = new JTextField("words"); a.setBounds(60, 20, 200, 24); JPasswordField b = new JPasswordField("words"); b.setBounds(60, 60, 200, 24);
  JPanel p = new JPanel(); p.setBounds(0, 150, 10, 10); p.setFocusable(true); f.add(p); f.add(a); f.add(b);
  f.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE); f.setVisible(true); p.requestFocusInWindow(); }); } }
